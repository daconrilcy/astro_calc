use super::*;

#[tokio::test]
async fn parallel_swiss_matches_sequential_windows() {
    use astral_calculator::application::ports::WindowAccess;
    use astral_calculator::application::window_calculation::{WindowProduct, WindowResponse};
    use astral_calculator::domain::{CandidateBirth, CandidateRequest};

    let limits = WindowPolicy {
        max_block_seconds: 128,
        timeout: Duration::from_secs(60),
        ..WindowPolicy::default()
    };
    let setup = Setup::new(limits, ephe()).await;
    let parallel = build_window_service(
        setup.pool.clone(),
        SwissEphemerisEngine::new(ephe()),
        runtime_options_from_env(),
        limits,
    );
    for local in [false, true] {
        for product in [WindowProduct::Natal, WindowProduct::Simplified] {
            let mut input = setup.request(128);
            if local {
                input["input"]["location"] = json!({"latitude_deg":45.75,"longitude_deg":4.85});
            }
            let request: CandidateRequest<CandidateBirth> = serde_json::from_value(input).unwrap();
            let access = |label: &str| WindowAccess {
                scope_hash: setup.scope.clone(),
                quota_by_secret: false,
                key_hash: hash_window_credential("test-key", label),
                secret_hash: Some(hash_window_credential("test-secret", SECRET)),
            };
            let expected = setup
                .service
                .calculate(
                    request.clone(),
                    access(&format!("serial-{local}-{product:?}")),
                    false,
                    product,
                )
                .await
                .unwrap();
            let actual = parallel
                .calculate(
                    request,
                    access(&format!("parallel-{local}-{product:?}")),
                    false,
                    product,
                )
                .await
                .unwrap();
            let (
                WindowResponse::Complete { result: expected },
                WindowResponse::Complete { result: actual },
            ) = (expected, actual)
            else {
                panic!("128-second window did not finish in one block");
            };
            assert_eq!(expected, actual, "local={local}, product={product:?}");
        }
    }
    parallel.shutdown();
    setup.service.shutdown();
    setup.cleanup().await;
}
