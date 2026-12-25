use std::sync::Mutex;

use astral_llm_application::reading_persistence::{
    ExplanationCacheKeyRecord, ExplanationCacheRecord, PersistedGenerationRunRecord,
    PersistedPromptTraceRecord, PersistedTokenUsageRecord, ReadingPersistence,
    ReadingPersistenceError,
};
use astral_llm_domain::chapter_orchestration::GenerationStepRecord;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Default)]
pub struct CapturePersistence {
    pub runs: Mutex<Vec<PersistedGenerationRunRecord>>,
    pub steps: Mutex<Vec<GenerationStepRecord>>,
    pub traces: Mutex<Vec<PersistedPromptTraceRecord>>,
}

#[async_trait]
impl ReadingPersistence for CapturePersistence {
    async fn upsert_run(
        &self,
        record: &PersistedGenerationRunRecord,
    ) -> Result<(), ReadingPersistenceError> {
        self.runs.lock().unwrap().push(record.clone());
        Ok(())
    }

    async fn insert_prompt_trace(
        &self,
        record: &PersistedPromptTraceRecord,
    ) -> Result<(), ReadingPersistenceError> {
        self.traces.lock().unwrap().push(record.clone());
        Ok(())
    }

    async fn insert_steps(
        &self,
        _: Uuid,
        steps: &[GenerationStepRecord],
    ) -> Result<Vec<Uuid>, ReadingPersistenceError> {
        self.steps.lock().unwrap().extend_from_slice(steps);
        Ok(steps.iter().map(|_| Uuid::new_v4()).collect())
    }

    async fn replace_run_token_usages(
        &self,
        _: Uuid,
        _: &[PersistedTokenUsageRecord],
    ) -> Result<(), ReadingPersistenceError> {
        Ok(())
    }

    async fn replace_step_token_usages(
        &self,
        _: Uuid,
        _: &[PersistedTokenUsageRecord],
    ) -> Result<(), ReadingPersistenceError> {
        Ok(())
    }

    async fn lookup_natal_explanations(
        &self,
        _: &[ExplanationCacheKeyRecord],
    ) -> Result<Vec<ExplanationCacheRecord>, ReadingPersistenceError> {
        Ok(Vec::new())
    }

    async fn upsert_natal_explanations(
        &self,
        _: &[ExplanationCacheRecord],
    ) -> Result<(), ReadingPersistenceError> {
        Ok(())
    }
}
