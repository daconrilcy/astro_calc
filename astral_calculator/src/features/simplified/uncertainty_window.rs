use chrono::{DateTime, Utc};

impl super::request::AstroSimplifiedNatalRequest {
    /// Iterate only the remaining admissible seconds, starting at the durable cursor.
    pub fn candidate_seconds(
        window: &crate::shared::time::UtcSecondWindow,
        cursor: u64,
    ) -> Result<impl Iterator<Item = DateTime<Utc>> + '_, crate::shared::error::RuntimeError> {
        window
            .seconds_from(cursor)
            .map_err(crate::shared::error::RuntimeError::InvalidEngineRequest)
    }
}
