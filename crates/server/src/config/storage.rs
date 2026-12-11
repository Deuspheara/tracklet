//! The object store (`S3_*`).
//!
//! Owns: `S3Config` and its reading. Must not: talk to the store (see `attachments`).
#[derive(Clone, Debug)]
pub struct S3Config {
    pub endpoint: String,
    pub access_key: String,
    pub secret_key: String,
    pub bucket: String,
}

impl S3Config {
    pub(super) fn read(var: &impl Fn(&str) -> Option<String>) -> Option<S3Config> {
        var("S3_ENDPOINT").map(|endpoint| S3Config {
            endpoint,
            access_key: var("S3_ACCESS_KEY").unwrap_or_default(),
            secret_key: var("S3_SECRET_KEY").unwrap_or_default(),
            bucket: var("S3_BUCKET").unwrap_or_else(|| "tracklet".into()),
        })
    }
}
