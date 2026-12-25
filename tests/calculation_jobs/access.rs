use super::harness::{id, unique, Harness, API_KEY, SECRET_A, SECRET_B};
use astral_llm_domain::integration::ServiceAvailability;
use astral_llm_infra::canonical_json_hash::{canonical_json_hash, job_logical_payload};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use uuid::Uuid;

const SERVICE: &str = "natal_simplified";

#[tokio::test]
async fn retired_horoscope_renderers_require_migration() {
    let h = Harness::new().await;
    for path in [
        "/v1/internal/horoscope/daily/render",
        "/v1/internal/horoscope/period/render",
    ] {
        let (status, response) = h
            .request(
                "POST",
                path,
                "tenant",
                Some(API_KEY),
                None,
                None,
                Some(&json!({"service_code": "horoscope_free_daily"})),
            )
            .await;
        assert_eq!(status, 422);
        assert_eq!(response["error"]["code"], "CONTRACT_MIGRATION_REQUIRED");
    }
}

fn accepted(status: u16, body: &Value) {
    assert!(matches!(status, 200 | 202), "unexpected {status}: {body}");
}

#[tokio::test]
async fn catalogue_examples_and_versions_are_served() {
    let h = Harness::new().await;
    let (status, catalogue) = h
        .request("GET", "/v1/services", "tenant", None, None, None, None)
        .await;
    assert_eq!(status, 200);
    let services = catalogue["services"].as_array().unwrap();
    assert_eq!(services.len(), 9);
    let active: HashSet<_> = services
        .iter()
        .map(|s| s["service_code"].as_str().unwrap())
        .collect();
    let (status, planned) = h
        .request(
            "GET",
            "/v1/services?include=planned",
            "tenant",
            None,
            None,
            None,
            None,
        )
        .await;
    assert_eq!(status, 200);
    let listed = planned["services"].as_array().unwrap();
    assert_eq!(listed.len(), 11);
    let mut protected = 0;
    let mut legacy = 0;
    let mut planned_count = 0;
    for service in h.catalog.integration_services.values() {
        let code = service.service_code.as_str();
        let path = format!("/v1/services/{code}/contract");
        let (status, contract) = h
            .request("GET", &path, "tenant", None, None, None, None)
            .await;
        assert_eq!(status, 200);
        let example = &contract["example_request"];
        assert_eq!(contract["service_code"], code);
        if code.starts_with("horoscope_") {
            let notes = contract["validation_notes"].as_array().unwrap();
            assert!(
                notes
                    .iter()
                    .any(|n| n == "chart_calculation_id is required"),
                "{code}"
            );
            assert!(
                notes
                    .iter()
                    .all(|n| !n.as_str().unwrap().contains("birth_data")),
                "{code}"
            );
            let links = contract["schema_links"].as_object().unwrap();
            for link in links.values() {
                let (status, schema) = h
                    .request(
                        "GET",
                        link.as_str().unwrap(),
                        "tenant",
                        None,
                        None,
                        None,
                        None,
                    )
                    .await;
                assert_eq!(status, 200, "{code}: {link}");
                assert!(schema.is_object(), "{code}: {link}");
                assert!(
                    schema.to_string().contains("chart_calculation_id")
                        || !link.as_str().unwrap().contains("request_v3"),
                    "{code}: {link}"
                );
            }
        }
        if service.availability == ServiceAvailability::Deprecated {
            legacy += 1;
            assert!(code.ends_with("_from_payload"));
            assert_eq!(
                contract["contracts"]["service_request"],
                "integration_job_request_v1"
            );
            assert_eq!(
                example,
                &service.example_request_json.clone().unwrap_or(Value::Null)
            );
            assert!(!active.contains(code));
            assert!(!listed.iter().any(|s| s["service_code"] == code));
            continue;
        }
        protected += 1;
        assert_eq!(example["service_code"], code);
        assert_eq!(example["contract_version"], "integration_job_request_v2");
        assert!(!service.supports_mercure, "{code}");
        let listed_service = listed.iter().find(|s| s["service_code"] == code).unwrap();
        assert_eq!(listed_service["supports_mercure"], false, "{code}");
        if service.availability == ServiceAvailability::Planned {
            planned_count += 1;
            assert!(!active.contains(code));
            assert!(listed.iter().any(|s| s["service_code"] == code));
            let (status, _) = h.submit("catalogue", SECRET_A, &unique(), example).await;
            assert_eq!(status, 404, "{code}");
            continue;
        }
        assert!(active.contains(code));
        let (status, response) = h.submit("catalogue", SECRET_A, &unique(), example).await;
        accepted(status, &response);
        assert_eq!(response["contract_version"], "integration_job_response_v2");
    }
    assert_eq!((protected, legacy, planned_count), (11, 5, 2));
    h.cancel_owned().await;
}

#[tokio::test]
async fn credentials_and_versions_are_required_before_creation() {
    let h = Harness::new().await;
    let body = h.example(SERVICE);
    let idem = unique();
    for (tenant, key, secret, idempotency) in [
        ("tenant", None, Some(SECRET_A), Some(idem.as_str())),
        ("", Some(API_KEY), Some(SECRET_A), Some(idem.as_str())),
        ("tenant", Some(API_KEY), None, Some(idem.as_str())),
        ("tenant", Some(API_KEY), Some("abc"), Some(idem.as_str())),
        (
            "tenant",
            Some(API_KEY),
            Some("gggggggggggggggggggggggggggggggg"),
            Some(idem.as_str()),
        ),
        ("tenant", Some(API_KEY), Some(SECRET_A), None),
    ] {
        let (status, response) = h
            .request(
                "POST",
                "/v1/jobs",
                tenant,
                key,
                secret,
                idempotency,
                Some(&body),
            )
            .await;
        assert!((400..500).contains(&status), "{status}: {response}");
    }
    let mut old = body.clone();
    old["contract_version"] = json!("integration_job_request_v1");
    let (status, response) = h.submit("tenant", SECRET_A, &idem, &old).await;
    assert_eq!(status, 422, "{response}");
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM llm_jobs WHERE idempotency_key=$1")
        .bind(&idem)
        .fetch_one(&h.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn concurrent_shared_key_submissions_are_scoped_and_replayable() {
    let h = Harness::new().await;
    let body = h.example(SERVICE);
    let idem = unique();
    let (a, b, replay) = tokio::join!(
        h.submit("same-tenant", SECRET_A, &idem, &body),
        h.submit("same-tenant", SECRET_B, &idem, &body),
        h.submit("same-tenant", SECRET_A, &idem, &body),
    );
    for (status, response) in [&a, &b, &replay] {
        accepted(*status, response);
    }
    let run_a = id(&a.1);
    let run_b = id(&b.1);
    assert_eq!(run_a, id(&replay.1));
    assert_ne!(run_a, run_b);
    for (run, secret) in [(run_a, SECRET_A), (run_b, SECRET_B)] {
        let row: (String, String, String) = sqlx::query_as(
            "SELECT resume_secret_hash, job_contract_version, to_jsonb(j)::text FROM llm_jobs j WHERE run_id=$1"
        ).bind(run).fetch_one(&h.pool).await.unwrap();
        assert_eq!(row.0, format!("{:x}", Sha256::digest(secret.as_bytes())));
        assert_eq!(row.1, "integration_job_request_v2");
        assert!(!row.2.contains(SECRET_A) && !row.2.contains(SECRET_B));
        assert!(!a.1.to_string().contains(secret) && !b.1.to_string().contains(secret));
    }
    let mut changed = body.clone();
    changed["payload"]["request"]["selection"]["astrology_profile"] = json!("modern");
    let (status, response) = h.submit("same-tenant", SECRET_A, &idem, &changed).await;
    assert_eq!(status, 409, "{response}");
    let (status, response) = h.submit("same-tenant", SECRET_A, &idem, &body).await;
    accepted(status, &response);
    assert_eq!(id(&response), run_a);
    h.cancel_owned().await;
}

#[tokio::test]
async fn historical_calculation_never_replays_into_protected_scope() {
    let h = Harness::new().await;
    let body = h.example(SERVICE);
    let mut old = body.clone();
    old["contract_version"] = json!("integration_job_request_v1");
    let idem = unique();
    let historical = Uuid::new_v4();
    let key_id = format!("key:{}", astral_llm_infra::hash_json(&json!(API_KEY)));
    sqlx::query(
        "WITH reservation AS (
           INSERT INTO llm_protected_run_ids(run_id) VALUES ($1) RETURNING run_id
         )
         INSERT INTO llm_jobs
         (run_id,service_code,tenant_id,api_key_id,idempotency_key,idempotency_payload_hash,
          request_payload_hash,request_json,status,result_json)
         SELECT run_id,$2,'legacy-owner',$3,$4,$5,$6,$7,'completed',$8 FROM reservation",
    )
    .bind(historical)
    .bind(SERVICE)
    .bind(key_id)
    .bind(&idem)
    .bind(canonical_json_hash(&job_logical_payload(&old)))
    .bind(canonical_json_hash(&old))
    .bind(&old)
    .bind(json!({"private_result": "historical-private-result"}))
    .execute(&h.pool)
    .await
    .unwrap();
    let historical_scope: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM llm_jobs j
         JOIN llm_protected_run_ids p ON p.run_id=j.run_id
         WHERE j.run_id=$1 AND j.job_contract_version IS NULL AND j.resume_secret_hash IS NULL)",
    )
    .bind(historical)
    .fetch_one(&h.pool)
    .await
    .unwrap();
    assert!(historical_scope);
    for secret in [None, Some(SECRET_A)] {
        let (status, response) = h
            .request(
                "GET",
                &format!("/v1/jobs/{historical}"),
                "legacy-owner",
                Some(API_KEY),
                secret,
                None,
                None,
            )
            .await;
        assert!(matches!(status, 401 | 403 | 404), "{status}: {response}");
        assert!(!response.to_string().contains("historical-private-result"));
    }
    let (status, response) = h.submit("legacy-owner", SECRET_A, &idem, &body).await;
    assert_eq!(status, 202, "{response}");
    let fresh = id(&response);
    assert_ne!(fresh, historical);
    assert_eq!(response["contract_version"], "integration_job_response_v2");
    let reserved: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM llm_protected_run_ids WHERE run_id=$1)")
            .bind(fresh)
            .fetch_one(&h.pool)
            .await
            .unwrap();
    assert!(reserved);
    h.terminal(fresh, true).await;
    let (status, replay) = h.submit("legacy-owner", SECRET_A, &idem, &body).await;
    assert_eq!(status, 200, "{replay}");
    assert_eq!(id(&replay), fresh);
    assert_eq!(replay["contract_version"], "integration_job_response_v2");
    assert_eq!(replay["result"]["reading_status"], "unavailable");
    assert!(!replay.to_string().contains("historical-private-result"));
    h.cancel_owned().await;
}

#[tokio::test]
async fn owner_reads_terminal_outcomes_without_cross_scope_or_audit_access() {
    let h = Harness::new().await;
    let body = h.example(SERVICE);
    for success in [true, false] {
        let (status, response) = h.submit("owner", SECRET_A, &unique(), &body).await;
        accepted(status, &response);
        assert_eq!(response["contract_version"], "integration_job_response_v2");
        let run = id(&response);
        let job_path = format!("/v1/jobs/{run}");
        let audit_path = format!("/v1/runs/{run}");
        h.terminal(run, success).await;
        let (status, result) = h
            .request(
                "GET",
                &job_path,
                "owner",
                Some(API_KEY),
                Some(SECRET_A),
                None,
                None,
            )
            .await;
        assert_eq!(status, 200, "{result}");
        assert_eq!(result["contract_version"], "integration_job_status_v2");
        if success {
            assert_eq!(
                result["result"]["calculation"]["private_result"],
                "resultat-confidentiel"
            );
            assert_eq!(result["result"]["reading_status"], "unavailable");
            assert!(result["result"]["reading"].is_null());
        } else {
            assert_eq!(result["error"]["private_error"], "erreur-confidentielle");
        }
        for (tenant, key, secret) in [
            ("other", API_KEY, SECRET_A),
            ("owner", API_KEY, SECRET_B),
            ("owner", "wrong-key", SECRET_A),
        ] {
            let (status, response) = h
                .request(
                    "GET",
                    &job_path,
                    tenant,
                    Some(key),
                    Some(secret),
                    None,
                    None,
                )
                .await;
            assert!(matches!(status, 401 | 404), "{status}: {response}");
            let serialized = response.to_string();
            assert!(
                !serialized.contains("resultat-confidentiel")
                    && !serialized.contains("erreur-confidentielle")
            );
            assert!(response.get("result").is_none());
        }
        let (status, _) = h
            .request(
                "GET",
                &audit_path,
                "owner",
                Some(API_KEY),
                Some(SECRET_A),
                None,
                None,
            )
            .await;
        assert_eq!(status, 404);
        sqlx::query("DELETE FROM llm_jobs WHERE run_id=$1")
            .bind(run)
            .execute(&h.pool)
            .await
            .unwrap();
        let (status, _) = h
            .request(
                "GET",
                &audit_path,
                "owner",
                Some(API_KEY),
                Some(SECRET_A),
                None,
                None,
            )
            .await;
        assert_eq!(status, 404);
        let reserved: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM llm_protected_run_ids WHERE run_id=$1)",
        )
        .bind(run)
        .fetch_one(&h.pool)
        .await
        .unwrap();
        assert!(reserved);
    }
    h.cancel_owned().await;
}

async fn insert_audit(h: &Harness, run: Uuid) {
    sqlx::query(
        "INSERT INTO llm_generation_runs
         (id,product_code,astro_contract_version,output_schema_version,prompt_family,prompt_version,
          provider_requested,model_requested,status,safety_status,input_hash)
         VALUES ($1,'natal_prompter','test','test','test','test','fake','fake','completed','passed','test')"
    ).bind(run).execute(&h.pool).await.unwrap();
}

#[tokio::test]
async fn reserved_generation_audit_is_private_before_link_and_after_purge() {
    let h = Harness::new().await;
    let (status, response) = h
        .submit("audit-owner", SECRET_A, &unique(), &h.example(SERVICE))
        .await;
    accepted(status, &response);
    let job = id(&response);
    let generation = Uuid::new_v4();
    let public = Uuid::new_v4();
    sqlx::query("INSERT INTO llm_protected_run_ids(run_id) VALUES ($1)")
        .bind(generation)
        .execute(&h.pool)
        .await
        .unwrap();
    insert_audit(&h, generation).await;
    insert_audit(&h, public).await;
    let private_path = format!("/v1/runs/{generation}");
    let public_path = format!("/v1/runs/{public}");
    let (status, _) = h
        .request(
            "GET",
            &private_path,
            "audit-owner",
            Some(API_KEY),
            Some(SECRET_A),
            None,
            None,
        )
        .await;
    assert_eq!(status, 404);
    let (status, _) = h
        .request(
            "GET",
            &public_path,
            "audit-owner",
            Some(API_KEY),
            None,
            None,
            None,
        )
        .await;
    assert_eq!(status, 200);
    sqlx::query("UPDATE llm_jobs SET generation_run_id=$2 WHERE run_id=$1")
        .bind(job)
        .bind(generation)
        .execute(&h.pool)
        .await
        .unwrap();
    let (status, _) = h
        .request(
            "GET",
            &private_path,
            "audit-owner",
            Some(API_KEY),
            Some(SECRET_A),
            None,
            None,
        )
        .await;
    assert_eq!(status, 404);
    sqlx::query("DELETE FROM llm_jobs WHERE run_id=$1")
        .bind(job)
        .execute(&h.pool)
        .await
        .unwrap();
    let (status, _) = h
        .request(
            "GET",
            &private_path,
            "audit-owner",
            Some(API_KEY),
            Some(SECRET_A),
            None,
            None,
        )
        .await;
    assert_eq!(status, 404);
    sqlx::query("DELETE FROM llm_generation_runs WHERE id = ANY($1)")
        .bind(vec![generation, public])
        .execute(&h.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM llm_protected_run_ids WHERE run_id=$1")
        .bind(generation)
        .execute(&h.pool)
        .await
        .unwrap();
    h.cancel_owned().await;
}

#[tokio::test]
async fn audit_visibility_uses_one_snapshot_during_protected_creation() {
    let h = Harness::new().await;
    let run = Uuid::new_v4();
    let mut tx = h.pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE llm_generation_runs IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await
        .unwrap();
    let path = format!("/v1/runs/{run}");
    let app = h.app.clone();
    let request = tokio::spawn(async move {
        use tower::ServiceExt;
        let req = axum::http::Request::get(path)
            .header("X-Api-Key", API_KEY)
            .body(axum::body::Body::empty())
            .unwrap();
        app.oneshot(req).await.unwrap().status()
    });
    let waiting = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND application_name=current_setting('application_name') AND wait_event_type='Lock' AND query LIKE '%FROM llm_generation_runs%')"
            ).fetch_one(&h.pool).await.unwrap();
            if waiting { break; }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }).await;
    if waiting.is_err() {
        tx.rollback().await.unwrap();
        panic!("audit did not reach the locked generation read");
    }
    sqlx::query("INSERT INTO llm_protected_run_ids(run_id) VALUES ($1)")
        .bind(run)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO llm_generation_runs
         (id,product_code,astro_contract_version,output_schema_version,prompt_family,prompt_version,
          provider_requested,model_requested,status,safety_status,input_hash)
         VALUES ($1,'natal_prompter','test','test','test','test','fake','fake','completed','passed','test')"
    ).bind(run).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(request.await.unwrap(), axum::http::StatusCode::NOT_FOUND);
    let (status, _) = h
        .request(
            "GET",
            &format!("/v1/runs/{run}"),
            "tenant",
            Some(API_KEY),
            None,
            None,
            None,
        )
        .await;
    assert_eq!(status, 404);
    sqlx::query("DELETE FROM llm_generation_runs WHERE id=$1")
        .bind(run)
        .execute(&h.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM llm_protected_run_ids WHERE run_id=$1")
        .bind(run)
        .execute(&h.pool)
        .await
        .unwrap();
}
