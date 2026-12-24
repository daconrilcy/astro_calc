use crate::shared::error::RuntimeError;

pub(super) async fn prepare_engine_candidate<
    R: crate::application::ports::CalculationProfileReader + ?Sized,
>(
    repository: &R,
    request: &crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
) -> Result<crate::application::chart_context::PreparedBirthCandidate, RuntimeError> {
    if request.input.location.is_none() {
        return Err(RuntimeError::InvalidEngineRequest(
            "full natal calculation requires a location".into(),
        ));
    }
    request.prepare_natal_snapshot(repository).await
}
