/// Préparation des demandes de calcul astrologique.
pub struct AstroEngineRequest;

impl AstroEngineRequest {
    pub async fn prepare_candidate<
        R: crate::application::ports::CalculationProfileReader + ?Sized,
    >(
        repository: &R,
        request: &crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
    ) -> Result<
        crate::application::chart_context::PreparedBirthCandidate,
        crate::shared::error::RuntimeError,
    > {
        super::resolve::prepare_engine_candidate(repository, request).await
    }
}

pub const LLM_PROJECTION_CONTRACT_VERSION: &str = "llm_projection_natal_v1";
