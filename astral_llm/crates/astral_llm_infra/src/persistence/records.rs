use super::*;

impl RunPersistence {
    pub async fn claim_idempotency(
        &self,
        key: &str,
        product_code: &str,
        run_id: Uuid,
        input_hash: &str,
        ttl_hours: i64,
    ) -> Result<IdempotencyClaim, sqlx::Error> {
        let expires = Utc::now() + Duration::hours(ttl_hours);
        let mut connection = TransactionConnection::acquire(&self.pool).await?;
        let mut tx = connection.begin().await?;

        let row = sqlx::query_as::<_, (Uuid, String, String, Option<serde_json::Value>)>(
            "SELECT run_id, status, input_hash, response_json FROM llm_idempotency_records \
             WHERE idempotency_key = $1 AND product_code = $2 AND expires_at > NOW() \
             FOR UPDATE",
        )
        .bind(key)
        .bind(product_code)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some((existing_run_id, status, existing_hash, response_json)) = row {
            if existing_hash != input_hash {
                tx.rollback().await?;
                connection.confirm_finished();
                return Ok(IdempotencyClaim::PayloadMismatch);
            }

            let claim = match status.as_str() {
                "completed" => {
                    let response = response_json.and_then(|v| serde_json::from_value(v).ok());
                    if let Some(response) = response {
                        IdempotencyClaim::Replay(response)
                    } else {
                        IdempotencyClaim::InProgress {
                            run_id: existing_run_id,
                        }
                    }
                }
                "pending" => IdempotencyClaim::InProgress {
                    run_id: existing_run_id,
                },
                "failed" | "safety_rejected" => {
                    sqlx::query(
                        "UPDATE llm_idempotency_records SET status = 'pending', run_id = $3, \
                         response_json = NULL, expires_at = $4 \
                         WHERE idempotency_key = $1 AND product_code = $2",
                    )
                    .bind(key)
                    .bind(product_code)
                    .bind(run_id)
                    .bind(expires)
                    .execute(&mut *tx)
                    .await?;
                    IdempotencyClaim::Acquired { run_id }
                }
                _ => IdempotencyClaim::InProgress {
                    run_id: existing_run_id,
                },
            };
            tx.commit().await?;
            connection.confirm_finished();
            return Ok(claim);
        }

        sqlx::query(
            r#"
            INSERT INTO llm_idempotency_records (
                idempotency_key, product_code, run_id, input_hash, status, expires_at
            ) VALUES ($1, $2, $3, $4, 'pending', $5)
            "#,
        )
        .bind(key)
        .bind(product_code)
        .bind(run_id)
        .bind(input_hash)
        .bind(expires)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        connection.confirm_finished();
        Ok(IdempotencyClaim::Acquired { run_id })
    }

    pub async fn find_idempotency(
        &self,
        key: &str,
        product_code: &str,
    ) -> Result<Option<IdempotencyHit>, sqlx::Error> {
        let row = sqlx::query_as::<_, (Uuid, String, String, Option<serde_json::Value>)>(
            "SELECT run_id, status, input_hash, response_json FROM llm_idempotency_records \
             WHERE idempotency_key = $1 AND product_code = $2 AND expires_at > NOW()",
        )
        .bind(key)
        .bind(product_code)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|(run_id, status, input_hash, response_json)| {
            let response = response_json.and_then(|v| serde_json::from_value(v).ok());
            IdempotencyHit {
                run_id,
                status,
                input_hash,
                response,
            }
        }))
    }

    pub async fn delete_idempotency_record(
        &self,
        key: &str,
        product_code: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "DELETE FROM llm_idempotency_records WHERE idempotency_key = $1 AND product_code = $2",
        )
        .bind(key)
        .bind(product_code)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn finalize_idempotency(
        &self,
        key: &str,
        product_code: &str,
        status: &str,
        response: Option<&GenerateReadingResponse>,
    ) -> Result<(), sqlx::Error> {
        let json = response.map(|r| serde_json::to_value(r).unwrap_or(serde_json::json!({})));
        sqlx::query(
            "UPDATE llm_idempotency_records SET status = $3, response_json = $4 \
             WHERE idempotency_key = $1 AND product_code = $2",
        )
        .bind(key)
        .bind(product_code)
        .bind(status)
        .bind(json)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_run_audit(&self, run_id: Uuid) -> Result<Option<RunAuditView>, sqlx::Error> {
        let mut connection = TransactionConnection::acquire(&self.pool).await?;
        let mut tx = connection.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await?;
        if protected_run(&mut tx, run_id).await? {
            tx.rollback().await?;
            connection.confirm_finished();
            return Ok(None);
        }
        let run = sqlx::query_as::<_, RunAuditRow>(
            r#"
            SELECT id, request_id, idempotency_key, product_code, user_language, generation_mode,
                   provider_requested, provider_used, model_requested, model_used,
                   status, safety_status, error_code, latency_ms, token_input, token_output,
                   selected_domains, fallback_used, created_at
            FROM llm_generation_runs
            WHERE id = $1
            "#,
        )
        .bind(run_id)
        .fetch_optional(&mut *tx)
        .await?;

        let Some(run) = run else {
            tx.rollback().await?;
            connection.confirm_finished();
            return Ok(None);
        };

        let steps = sqlx::query_as::<_, RunAuditStepView>(
            r#"
            SELECT id, step_type, chapter_code, provider, model, status,
                   input_tokens, output_tokens, latency_ms, error_code, created_at
            FROM llm_generation_steps
            WHERE run_id = $1
            ORDER BY created_at ASC
            "#,
        )
        .bind(run_id)
        .fetch_all(&mut *tx)
        .await?;

        let run_usage_rows = sqlx::query_as::<_, TokenUsageItemView>(
            r#"
            SELECT usage_type_code, usage_subtype, token_count,
                   unit_price_usd_per_mtok, estimated_cost_usd, provider_metric_name
            FROM llm_generation_run_token_usages
            WHERE run_id = $1
            ORDER BY id ASC
            "#,
        )
        .bind(run_id)
        .fetch_all(&mut *tx)
        .await?;

        let mut steps = steps;
        for step in &mut steps {
            let rows = sqlx::query_as::<_, TokenUsageItemView>(
                r#"
                SELECT usage_type_code, usage_subtype, token_count,
                       unit_price_usd_per_mtok, estimated_cost_usd, provider_metric_name
                FROM llm_generation_step_token_usages
                WHERE step_id = $1
                ORDER BY id ASC
                "#,
            )
            .bind(step.id)
            .fetch_all(&mut *tx)
            .await?;
            step.token_usage = build_public_usage(&step.provider, &step.model, None, rows);
        }

        let prompt_traces = sqlx::query_as::<_, RunAuditPromptTraceView>(
            r#"
            SELECT chapter_code, step_type, attempt, prompt_family, prompt_version,
                   message_count, compiled_prompt, messages_json, created_at
            FROM llm_generation_prompt_traces
            WHERE run_id = $1
            ORDER BY created_at ASC, id ASC
            "#,
        )
        .bind(run_id)
        .fetch_all(&mut *tx)
        .await?;

        let run_provider = run
            .provider_used
            .clone()
            .unwrap_or_else(|| run.provider_requested.clone());
        let run_model = run
            .model_used
            .clone()
            .unwrap_or_else(|| run.model_requested.clone());
        let token_usage = build_public_usage(&run_provider, &run_model, None, run_usage_rows);

        tx.commit().await?;
        connection.confirm_finished();
        Ok(Some(run.into_view(steps, prompt_traces, token_usage)))
    }
}

/// Check protected and historical jobs in the caller's snapshot.
async fn protected_run(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    run_id: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        r#"
            SELECT EXISTS (SELECT 1 FROM llm_protected_run_ids WHERE run_id = $1)
                OR EXISTS (
                    SELECT 1 FROM llm_jobs j
                    WHERE (j.run_id = $1 OR j.generation_run_id = $1)
                      AND (j.job_contract_version IS NOT NULL OR NOT EXISTS (
                          SELECT 1 FROM llm_integration_services s
                          WHERE s.service_code = j.service_code
                            AND s.orchestration_mode = 'interpretation_only'
                            AND s.service_request_contract = 'integration_job_request_v1'
                            AND right(s.service_code, 13) = '_from_payload'
                      ))
                )
            "#,
    )
    .bind(run_id)
    .fetch_one(&mut **tx)
    .await
}
