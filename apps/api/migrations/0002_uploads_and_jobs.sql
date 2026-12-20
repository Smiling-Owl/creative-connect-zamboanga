-- JUNTO Milestone 2 Wave 1: Protected Evidence Uploads & Postgres SKIP LOCKED Job Queue

CREATE TABLE evidence_uploads (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    owner_user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    creative_record_id uuid REFERENCES creative_records(id) ON DELETE SET NULL,
    object_key text NOT NULL UNIQUE,
    original_filename text NOT NULL,
    content_type text NOT NULL CHECK (
        content_type IN ('image/jpeg', 'image/png', 'image/webp', 'application/pdf')
    ),
    size_bytes bigint NOT NULL CHECK (size_bytes > 0 AND size_bytes <= 5242880),
    sha256_hex text NOT NULL,
    exif_stripped boolean NOT NULL DEFAULT false,
    approved_for_public boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX idx_evidence_uploads_owner ON evidence_uploads(owner_user_id);
CREATE INDEX idx_evidence_uploads_record
    ON evidence_uploads(creative_record_id) WHERE creative_record_id IS NOT NULL;

CREATE TABLE jobs (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    kind text NOT NULL CHECK (
        kind IN (
            'send_email',
            'send_sms',
            'overdue_review_digest',
            'profile_refresh_reminder'
        )
    ),
    payload jsonb NOT NULL,
    state text NOT NULL DEFAULT 'queued' CHECK (
        state IN ('queued', 'running', 'succeeded', 'dead_letter')
    ),
    attempts integer NOT NULL DEFAULT 0,
    max_attempts integer NOT NULL DEFAULT 5,
    run_after timestamptz NOT NULL DEFAULT now(),
    last_error text,
    locked_at timestamptz,
    completed_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX idx_jobs_claimable ON jobs(run_after, id) WHERE state = 'queued';
