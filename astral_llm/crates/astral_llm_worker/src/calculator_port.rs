use astral_llm_application::core::calculator::{CalculatorPort, CalculatorReply};
use astral_llm_domain::{GenerationError, GenerationErrorCode};
use astral_llm_infra::{
    calculator_client::NatalCalculationReply, CalculatorClient, JobPersistence, JobRecord,
};
use serde_json::Value;
use std::sync::Arc;

pub struct WorkerCalculatorPort {
    client: CalculatorClient,
    jobs: Arc<JobPersistence>,
    job: JobRecord,
    stale_secs: i64,
}

impl WorkerCalculatorPort {
    pub fn new(
        client: CalculatorClient,
        jobs: Arc<JobPersistence>,
        job: JobRecord,
        stale_secs: i64,
    ) -> Self {
        Self {
            client,
            jobs,
            job,
            stale_secs,
        }
    }

    async fn owned<T>(&self, result: Result<T, GenerationError>) -> Result<T, GenerationError> {
        if !matches!(
            self.jobs.touch_heartbeat(&self.job, self.stale_secs).await,
            Ok(true)
        ) {
            return Err(GenerationError::new(
                GenerationErrorCode::ProviderUnavailable,
                "job ownership expired",
            ));
        }
        result
    }
}

impl CalculatorPort for WorkerCalculatorPort {
    async fn calculate_simplified_natal(
        &self,
        request: &Value,
    ) -> Result<CalculatorReply, GenerationError> {
        self.owned(Box::pin(self.client.calculate_simplified_natal(request)).await)
            .await
            .map(map_reply)
    }

    async fn calculate_natal(&self, request: &Value) -> Result<CalculatorReply, GenerationError> {
        self.owned(Box::pin(self.client.calculate_natal(request)).await)
            .await
            .map(map_reply)
    }

    async fn calculate_horoscope_daily_natal(
        &self,
        request: &Value,
    ) -> Result<Value, GenerationError> {
        self.owned(Box::pin(self.client.calculate_horoscope_daily_natal(request)).await)
            .await
    }

    async fn calculate_horoscope_period_natal(
        &self,
        request: &Value,
    ) -> Result<Value, GenerationError> {
        self.owned(Box::pin(self.client.calculate_horoscope_period_natal(request)).await)
            .await
    }
}

fn map_reply(reply: NatalCalculationReply) -> CalculatorReply {
    match reply {
        NatalCalculationReply::Complete(value) => CalculatorReply::Complete(value),
        NatalCalculationReply::Progress { cursor, total } => {
            CalculatorReply::Progress { cursor, total }
        }
    }
}
