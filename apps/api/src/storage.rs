use std::env;
use std::path::PathBuf;

use chrono::Utc;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use crate::error::ApiError;

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone)]
pub enum ObjectStorage {
    Local(LocalFsStorage),
    S3(S3Storage),
}

#[derive(Clone)]
pub struct LocalFsStorage {
    root: PathBuf,
}

#[derive(Clone)]
pub struct S3Storage {
    endpoint: String,
    bucket: String,
    region: String,
    access_key: String,
    secret_key: String,
    client: reqwest::Client,
}

impl ObjectStorage {
    /// Uses S3/R2/MinIO when `S3_BUCKET`, `S3_ENDPOINT`, `S3_ACCESS_KEY`, and `S3_SECRET_KEY`
    /// are all configured; otherwise defaults to local filesystem storage.
    pub fn from_env() -> Self {
        let bucket = env_non_empty("S3_BUCKET");
        let endpoint = env_non_empty("S3_ENDPOINT");
        let access_key = env_non_empty("S3_ACCESS_KEY");
        let secret_key = env_non_empty("S3_SECRET_KEY");

        if let (Some(bucket), Some(endpoint), Some(access_key), Some(secret_key)) =
            (bucket, endpoint, access_key, secret_key)
        {
            let region = env_non_empty("S3_REGION").unwrap_or_else(|| "auto".to_string());
            return Self::S3(S3Storage {
                endpoint: endpoint.trim_end_matches('/').to_string(),
                bucket,
                region,
                access_key,
                secret_key,
                client: reqwest::Client::new(),
            });
        }

        let root = env_non_empty("UPLOAD_LOCAL_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| env::temp_dir().join("junto-uploads"));
        Self::Local(LocalFsStorage { root })
    }

    pub fn local_temp() -> Self {
        Self::Local(LocalFsStorage {
            root: env::temp_dir().join("junto-uploads-test"),
        })
    }

    pub async fn put(&self, key: &str, bytes: &[u8], content_type: &str) -> Result<(), ApiError> {
        validate_object_key(key)?;
        match self {
            Self::Local(local) => local.put(key, bytes).await,
            Self::S3(s3) => s3.put(key, bytes, content_type).await,
        }
    }

    pub async fn get(&self, key: &str) -> Result<Vec<u8>, ApiError> {
        validate_object_key(key)?;
        match self {
            Self::Local(local) => local.get(key).await,
            Self::S3(s3) => s3.get(key).await,
        }
    }

    pub async fn delete(&self, key: &str) -> Result<(), ApiError> {
        validate_object_key(key)?;
        match self {
            Self::Local(local) => local.delete(key).await,
            Self::S3(s3) => s3.delete(key).await,
        }
    }

    /// Returns a SigV4 presigned GET URL for S3/R2/MinIO, or `None` for local storage
    /// (callers fall back to `/api/v1/uploads/{id}/download`).
    pub fn presigned_get_url(
        &self,
        key: &str,
        expires_secs: u64,
    ) -> Result<Option<String>, ApiError> {
        validate_object_key(key)?;
        match self {
            Self::Local(_) => Ok(None),
            Self::S3(s3) => Ok(Some(s3.presigned_get_url(key, expires_secs)?)),
        }
    }
}

fn env_non_empty(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn validate_object_key(key: &str) -> Result<(), ApiError> {
    if key.is_empty() || key.contains("..") || key.starts_with('/') || key.contains('\\') {
        return Err(ApiError::BadRequest("Invalid storage key.".to_string()));
    }
    Ok(())
}

impl LocalFsStorage {
    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), ApiError> {
        let path = self.root.join(key);
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| ApiError::Internal(format!("create upload dir failed: {e}")))?;
        }
        tokio::fs::write(&path, bytes)
            .await
            .map_err(|e| ApiError::Internal(format!("write upload failed: {e}")))?;
        Ok(())
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, ApiError> {
        let path = self.root.join(key);
        tokio::fs::read(&path).await.map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                ApiError::NotFound
            } else {
                ApiError::Internal(format!("read upload failed: {err}"))
            }
        })
    }

    async fn delete(&self, key: &str) -> Result<(), ApiError> {
        let path = self.root.join(key);
        match tokio::fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(ApiError::Internal(format!("delete upload failed: {err}"))),
        }
    }
}

impl S3Storage {
    fn host(&self) -> Result<&str, ApiError> {
        let stripped = self
            .endpoint
            .strip_prefix("https://")
            .or_else(|| self.endpoint.strip_prefix("http://"))
            .ok_or_else(|| {
                ApiError::Internal("S3_ENDPOINT must start with http:// or https://".to_string())
            })?;
        Ok(stripped.split('/').next().unwrap_or(stripped))
    }

    fn canonical_uri(&self, key: &str) -> String {
        format!("/{}/{}", self.bucket, key.trim_start_matches('/'))
    }

    fn object_url(&self, key: &str) -> String {
        format!("{}{}", self.endpoint, self.canonical_uri(key))
    }

    async fn put(&self, key: &str, bytes: &[u8], content_type: &str) -> Result<(), ApiError> {
        let now = Utc::now();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();
        let payload_hash = hex::encode(Sha256::digest(bytes));
        let host = self.host()?;
        let canonical_uri = self.canonical_uri(key);

        let canonical_headers = format!(
            "content-type:{content_type}\nhost:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
        );
        let signed_headers = "content-type;host;x-amz-content-sha256;x-amz-date";
        let canonical_request = format!(
            "PUT\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
        );
        let scope = format!("{date_stamp}/{}/s3/aws4_request", self.region);
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
            hex::encode(Sha256::digest(canonical_request.as_bytes()))
        );
        let signature =
            sigv4_signature(&self.secret_key, &date_stamp, &self.region, &string_to_sign)?;
        let authorization = format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
            self.access_key
        );

        let resp = self
            .client
            .put(self.object_url(key))
            .header("content-type", content_type)
            .header("x-amz-content-sha256", payload_hash)
            .header("x-amz-date", amz_date)
            .header("authorization", authorization)
            .body(bytes.to_vec())
            .send()
            .await
            .map_err(|e| ApiError::Internal(format!("s3 put request failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(ApiError::Internal(format!(
                "s3 put returned status {}",
                resp.status()
            )));
        }
        Ok(())
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, ApiError> {
        let url = self.presigned_get_url(key, 60)?;
        let resp = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|e| ApiError::Internal(format!("s3 get request failed: {e}")))?;

        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(ApiError::NotFound);
        }
        if !resp.status().is_success() {
            return Err(ApiError::Internal(format!(
                "s3 get returned status {}",
                resp.status()
            )));
        }
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| ApiError::Internal(format!("s3 read body failed: {e}")))
    }

    async fn delete(&self, key: &str) -> Result<(), ApiError> {
        let now = Utc::now();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();
        let payload_hash = hex::encode(Sha256::digest(b""));
        let host = self.host()?;
        let canonical_uri = self.canonical_uri(key);

        let canonical_headers = format!(
            "host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
        );
        let signed_headers = "host;x-amz-content-sha256;x-amz-date";
        let canonical_request = format!(
            "DELETE\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
        );
        let scope = format!("{date_stamp}/{}/s3/aws4_request", self.region);
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
            hex::encode(Sha256::digest(canonical_request.as_bytes()))
        );
        let signature =
            sigv4_signature(&self.secret_key, &date_stamp, &self.region, &string_to_sign)?;
        let authorization = format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
            self.access_key
        );

        let resp = self
            .client
            .delete(self.object_url(key))
            .header("x-amz-content-sha256", payload_hash)
            .header("x-amz-date", amz_date)
            .header("authorization", authorization)
            .send()
            .await
            .map_err(|e| ApiError::Internal(format!("s3 delete request failed: {e}")))?;

        if resp.status() == reqwest::StatusCode::NOT_FOUND || resp.status().is_success() {
            return Ok(());
        }
        Err(ApiError::Internal(format!(
            "s3 delete returned status {}",
            resp.status()
        )))
    }

    fn presigned_get_url(&self, key: &str, expires_secs: u64) -> Result<String, ApiError> {
        let now = Utc::now();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();
        let host = self.host()?;
        let canonical_uri = self.canonical_uri(key);
        let scope = format!("{date_stamp}/{}/s3/aws4_request", self.region);
        let credential = percent_encode(&format!("{}/{scope}", self.access_key));

        let canonical_query = format!(
            "X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential={credential}&X-Amz-Date={amz_date}&X-Amz-Expires={expires_secs}&X-Amz-SignedHeaders=host"
        );
        let canonical_request = format!(
            "GET\n{canonical_uri}\n{canonical_query}\nhost:{host}\n\nhost\nUNSIGNED-PAYLOAD"
        );
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
            hex::encode(Sha256::digest(canonical_request.as_bytes()))
        );
        let signature =
            sigv4_signature(&self.secret_key, &date_stamp, &self.region, &string_to_sign)?;

        Ok(format!(
            "{}?{canonical_query}&X-Amz-Signature={signature}",
            self.object_url(key)
        ))
    }
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Result<Vec<u8>, ApiError> {
    let mut mac = HmacSha256::new_from_slice(key)
        .map_err(|e| ApiError::Internal(format!("hmac init failed: {e}")))?;
    mac.update(data);
    Ok(mac.finalize().into_bytes().to_vec())
}

fn sigv4_signature(
    secret_key: &str,
    date_stamp: &str,
    region: &str,
    string_to_sign: &str,
) -> Result<String, ApiError> {
    let k_date = hmac_sha256(
        format!("AWS4{secret_key}").as_bytes(),
        date_stamp.as_bytes(),
    )?;
    let k_region = hmac_sha256(&k_date, region.as_bytes())?;
    let k_service = hmac_sha256(&k_region, b"s3")?;
    let k_signing = hmac_sha256(&k_service, b"aws4_request")?;
    let sig = hmac_sha256(&k_signing, string_to_sign.as_bytes())?;
    Ok(hex::encode(sig))
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
