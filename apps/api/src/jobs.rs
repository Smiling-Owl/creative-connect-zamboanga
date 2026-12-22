use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::notifications::NotificationClient;

pub const JOB_SEND_EMAIL: &str = "send_email";
pub const JOB_SEND_SMS: &str = "send_sms";
pub const JOB_OVERDUE_REVIEW_DIGEST: &str = "overdue_review_digest";
pub const JOB_PROFILE_REFRESH_REMINDER: &str = "profile_refresh_reminder";

#[derive(sqlx::FromRow)]
struct ClaimedJobRow {
    id: i64,
    kind: String,
    payload: Value,
    attempts: i32,
    max_attempts: i32,
}

/// Enqueues a durable background job inside the caller's SQLx transaction.
pub async fn enqueue_job(
    tx: &mut Transaction<'_, Postgres>,
    kind: &str,
    payload: Value,
    run_after: Option<DateTime<Utc>>,
) -> Result<i64, sqlx::Error> {
    let run_at = run_after.unwrap_or_else(Utc::now);
    sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO jobs (kind, payload, run_after)
        VALUES ($1, $2, $3)
        RETURNING id
        "#,
    )
    .bind(kind)
    .bind(payload)
    .bind(run_at)
    .fetch_one(&mut **tx)
    .await
}

/// Enqueues a `send_email` job for a linked user if the user has an email address on file.
pub async fn enqueue_user_email_notification(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Option<Uuid>,
    subject: &str,
    text: &str,
) -> Result<(), sqlx::Error> {
    let Some(uid) = user_id else {
        return Ok(());
    };
    let email: Option<String> = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(uid)
        .fetch_optional(&mut **tx)
        .await?
        .flatten();
    let Some(to) = email.filter(|e| !e.trim().is_empty()) else {
        return Ok(());
    };

    let _ = enqueue_job(
        tx,
        JOB_SEND_EMAIL,
        json!({
            "to": to,
            "subject": subject,
            "text": text
        }),
        None,
    )
    .await?;
    Ok(())
}

/// Enqueues daily overdue-review and stale-profile-refresh digest jobs (idempotent per UTC day).
/// Returns the number of new jobs enqueued.
pub async fn enqueue_scheduled_digests(pool: &PgPool) -> Result<i64, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let mut enqueued = 0i64;

    let overdue_exists: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM jobs
            WHERE kind = $1
              AND created_at >= date_trunc('day', now() AT TIME ZONE 'UTC')
        )
        "#,
    )
    .bind(JOB_OVERDUE_REVIEW_DIGEST)
    .fetch_one(&mut *tx)
    .await?;

    if !overdue_exists {
        let overdue_count: i64 = sqlx::query_scalar(
            r#"
            SELECT count(*)::bigint
            FROM creative_records
            WHERE duplicate_linked_to_id IS NULL
              AND app_state IN ('received', 'under_review')
              AND latest_receipt_at <= now() - interval '5 days'
            "#,
        )
        .fetch_one(&mut *tx)
        .await?;

        if overdue_count > 0 {
            let _ = enqueue_job(
                &mut tx,
                JOB_OVERDUE_REVIEW_DIGEST,
                json!({ "overdueCount": overdue_count }),
                None,
            )
            .await?;
            enqueued += 1;
        }
    }

    let refresh_exists: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM jobs
            WHERE kind = $1
              AND created_at >= date_trunc('day', now() AT TIME ZONE 'UTC')
        )
        "#,
    )
    .bind(JOB_PROFILE_REFRESH_REMINDER)
    .fetch_one(&mut *tx)
    .await?;

    if !refresh_exists {
        let stale_count: i64 = sqlx::query_scalar(
            r#"
            SELECT count(*)::bigint
            FROM creative_records
            WHERE duplicate_linked_to_id IS NULL
              AND app_state = 'verified'
              AND COALESCE(last_confirmed_at, updated_at) <= now() - interval '180 days'
            "#,
        )
        .fetch_one(&mut *tx)
        .await?;

        if stale_count > 0 {
            let _ = enqueue_job(
                &mut tx,
                JOB_PROFILE_REFRESH_REMINDER,
                json!({ "staleCount": stale_count }),
                None,
            )
            .await?;
            enqueued += 1;
        }
    }

    tx.commit().await?;
    Ok(enqueued)
}

/// Claims and processes the next runnable job using `FOR UPDATE SKIP LOCKED`.
/// Returns `Ok(true)` if a job was claimed and processed, or `Ok(false)` if the queue is empty.
pub async fn process_next_job(
    pool: &PgPool,
    notifier: &NotificationClient,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let claimed = sqlx::query_as::<_, ClaimedJobRow>(
        r#"
        SELECT id, kind, payload, attempts, max_attempts
        FROM jobs
        WHERE state = 'queued'
          AND run_after <= now()
        ORDER BY run_after ASC, id ASC
        FOR UPDATE SKIP LOCKED
        LIMIT 1
        "#,
    )
    .fetch_optional(&mut *tx)
    .await?;

    let Some(job) = claimed else {
        tx.commit().await?;
        return Ok(false);
    };

    let new_attempts = job.attempts + 1;
    sqlx::query(
        r#"
        UPDATE jobs
        SET state = 'running',
            attempts = $1,
            locked_at = now()
        WHERE id = $2
        "#,
    )
    .bind(new_attempts)
    .bind(job.id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let outcome = execute_job(pool, &job.kind, &job.payload, notifier).await;

    match outcome {
        Ok(()) => {
            sqlx::query(
                r#"
                UPDATE jobs
                SET state = 'succeeded',
                    last_error = NULL,
                    completed_at = now()
                WHERE id = $1
                "#,
            )
            .bind(job.id)
            .execute(pool)
            .await?;
        }
        Err(err) => {
            if new_attempts >= job.max_attempts {
                sqlx::query(
                    r#"
                    UPDATE jobs
                    SET state = 'dead_letter',
                        last_error = $1,
                        completed_at = now()
                    WHERE id = $2
                    "#,
                )
                .bind(&err)
                .bind(job.id)
                .execute(pool)
                .await?;
            } else {
                let exponent = u32::try_from(new_attempts).unwrap_or(5).min(10);
                let backoff_secs = f64::from(10u32.saturating_mul(2u32.saturating_pow(exponent)));
                sqlx::query(
                    r#"
                    UPDATE jobs
                    SET state = 'queued',
                        last_error = $1,
                        run_after = now() + make_interval(secs => $2)
                    WHERE id = $3
                    "#,
                )
                .bind(&err)
                .bind(backoff_secs)
                .bind(job.id)
                .execute(pool)
                .await?;
            }
        }
    }

    Ok(true)
}

async fn execute_job(
    pool: &PgPool,
    kind: &str,
    payload: &Value,
    notifier: &NotificationClient,
) -> Result<(), String> {
    match kind {
        JOB_SEND_EMAIL => {
            let to = payload
                .get("to")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing email 'to' field".to_string())?;
            let subject = payload
                .get("subject")
                .and_then(Value::as_str)
                .unwrap_or("JUNTO update");
            let text = payload.get("text").and_then(Value::as_str).unwrap_or("");
            notifier.send_email(to, subject, text).await
        }
        JOB_SEND_SMS => {
            let number = payload
                .get("number")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing sms 'number' field".to_string())?;
            let message = payload.get("message").and_then(Value::as_str).unwrap_or("");
            notifier.send_sms(number, message).await
        }
        JOB_OVERDUE_REVIEW_DIGEST => {
            let count = payload
                .get("overdueCount")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let council_emails: Vec<String> = sqlx::query_scalar(
                r#"
                SELECT email
                FROM users
                WHERE role = 'council'
                  AND is_active = true
                  AND email IS NOT NULL
                "#,
            )
            .fetch_all(pool)
            .await
            .map_err(|e| format!("load council recipients failed: {e}"))?;

            for email in council_emails {
                notifier
                    .send_email(
                        &email,
                        "JUNTO: Daily overdue review digest",
                        &format!(
                            "{count} creative application(s) have been awaiting council review for 5+ days."
                        ),
                    )
                    .await?;
            }
            Ok(())
        }
        JOB_PROFILE_REFRESH_REMINDER => {
            let count = payload
                .get("staleCount")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let council_emails: Vec<String> = sqlx::query_scalar(
                r#"
                SELECT email
                FROM users
                WHERE role = 'council'
                  AND is_active = true
                  AND email IS NOT NULL
                "#,
            )
            .fetch_all(pool)
            .await
            .map_err(|e| format!("load council recipients failed: {e}"))?;

            for email in council_emails {
                notifier
                    .send_email(
                        &email,
                        "JUNTO: Profile refresh reminder summary",
                        &format!(
                            "{count} verified creative record(s) have not been confirmed in over 180 days."
                        ),
                    )
                    .await?;
            }
            Ok(())
        }
        other => Err(format!("unsupported job kind: {other}")),
    }
}
