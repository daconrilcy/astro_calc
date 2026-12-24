use crate::shared::error::RuntimeError;

pub const PLANETARY_SCOPE: &str = "planetary_positions";
pub const ANGULAR_SCOPE: &str = "angular_chart";

impl super::request::AstroSimplifiedNatalRequest {
    /// Resolve the prepared candidate on the whole-second UTC grid.
    pub fn resolve_candidate_window(
        prepared: &crate::application::chart_context::PreparedBirthCandidate,
    ) -> Result<crate::shared::time::UtcSecondWindow, RuntimeError> {
        crate::shared::time::resolve_prepared_window(
            prepared.precision.exact_utc,
            prepared.precision.civil_window.as_ref(),
            prepared.precision.timezone.as_deref(),
            &prepared.request.input.precision,
            prepared.profile.profile.max_civil_window_seconds,
        )
        .map_err(RuntimeError::InvalidEngineRequest)
    }
}
