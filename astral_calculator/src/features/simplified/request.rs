/// Préparation des faits simplifiés.
pub struct AstroSimplifiedNatalRequest;

impl AstroSimplifiedNatalRequest {
    pub async fn prepare_candidate<
        R: crate::application::ports::CalculationProfileReader + ?Sized,
    >(
        repository: &R,
        request: &crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
    ) -> Result<
        crate::application::chart_context::PreparedBirthCandidate,
        crate::shared::error::RuntimeError,
    > {
        crate::application::chart_context::prepare_birth_candidate(repository, request).await
    }
}
