use super::*;
use astral_llm_application::reading_persistence::{
    ExplanationCacheKeyRecord, ExplanationCacheRecord, PersistedGenerationRunRecord,
    PersistedPromptTraceRecord, PersistedRunStatus, PersistedTokenUsageRecord, ReadingPersistence,
    ReadingPersistenceError,
};
use astral_llm_domain::chapter_orchestration::GenerationStepRecord;
use uuid::Uuid;

#[derive(Default)]
struct OrderedPersistence {
    events: Mutex<Vec<(Uuid, &'static str)>>,
    deny_open: bool,
}

#[async_trait]
impl ReadingPersistence for OrderedPersistence {
    async fn upsert_run(
        &self,
        record: &PersistedGenerationRunRecord,
    ) -> Result<(), ReadingPersistenceError> {
        if self.deny_open {
            return Err(ReadingPersistenceError::Operation {
                operation: "upsert_run",
                message: "denied".into(),
            });
        }
        let event = if record.status == PersistedRunStatus::Pending {
            "pending"
        } else {
            "finished"
        };
        self.events.lock().await.push((record.id, event));
        Ok(())
    }

    async fn insert_prompt_trace(
        &self,
        record: &PersistedPromptTraceRecord,
    ) -> Result<(), ReadingPersistenceError> {
        let mut events = self.events.lock().await;
        assert_eq!(events.first(), Some(&(record.run_id, "pending")));
        events.push((record.run_id, "trace"));
        Ok(())
    }

    async fn insert_steps(
        &self,
        _: Uuid,
        _: &[GenerationStepRecord],
    ) -> Result<Vec<Uuid>, ReadingPersistenceError> {
        Ok(vec![])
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
        let mut events = self.events.lock().await;
        assert_eq!(events.first().map(|event| event.1), Some("pending"));
        let id = events[0].0;
        events.push((id, "explanations"));
        Ok(vec![])
    }
    async fn upsert_natal_explanations(
        &self,
        _: &[ExplanationCacheRecord],
    ) -> Result<(), ReadingPersistenceError> {
        Ok(())
    }
}

#[tokio::test]
async fn natal_explanations_require_an_open_run_and_finish_it_once() {
    for deny_open in [false, true] {
        let persistence = Arc::new(OrderedPersistence {
            deny_open,
            ..Default::default()
        });
        let provider = Arc::new(CaptureProvider::new(ProviderKind::OpenAi));
        let use_case = use_case_with_persistence(provider.clone(), Some(persistence.clone()));
        let calculator = FixtureCalculator::full_natal();
        let executor = IntegrationJobExecutor::new(&calculator, &use_case);
        let service = service(
            "natal_basic",
            "legacy_unified",
            CalculationMode::FullNatal,
            "astro_engine_request_v2",
        );
        let job = astral_llm_application::ValidatedIntegrationJob {
            service_code: "natal_basic".into(),
            profile_code: "natal_basic".into(),
            envelope: serde_json::Value::Null,
            payload: serde_json::json!({}),
            user_language: "fr".into(),
            audience_level: "beginner".into(),
        };
        let id = "00000000-0000-0000-0000-000000000456";
        let result = executor.execute(&service, &job, Some(id)).await.unwrap();
        let events = persistence.events.lock().await;
        if deny_open {
            assert!(events.is_empty());
            assert!(provider.requests.lock().await.is_empty());
            assert!(
                matches!(result.outcome, astral_llm_application::UnifiedReadingOutcome::Reading { reading: astral_llm_domain::GenerateReadingResponse::Failed { error, .. }, .. } if error.code == astral_llm_domain::GenerationErrorCode::PersistenceFailed)
            );
        } else {
            assert!(events.iter().all(|(run, _)| run.to_string() == id));
            assert_eq!(events.first().unwrap().1, "pending");
            assert_eq!(events.last().unwrap().1, "finished");
            assert_eq!(
                events
                    .iter()
                    .filter(|(_, event)| *event == "pending")
                    .count(),
                1
            );
            assert_eq!(
                events
                    .iter()
                    .filter(|(_, event)| *event == "finished")
                    .count(),
                1
            );
            assert!(events.iter().any(|(_, event)| *event == "explanations"));
            assert!(events.iter().any(|(_, event)| *event == "trace"));
        }
    }
}
