use astral_calculator::application::chart_context::prepare_birth_candidate;
use astral_calculator::application::ports::SimplifiedCatalogStore;
use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
use astral_calculator::astrology::uncertainty::{WindowAccumulator, WindowSummary};
use astral_calculator::domain::{CandidateBirth, CandidateRequest, RuntimeOptions};
use astral_calculator::features::natal::application::natal_calculation_service::{
    NatalCalculationService, PreparedCalculationWindow,
};
use astral_calculator::features::simplified::AstroSimplifiedNatalRequest;
use astral_calculator::infra::db::{
    calculation_repository::CalculationRepository, catalog_repository::CatalogRepository,
    reference_repository::ReferenceRepository,
    simplified_catalog_repository::SimplifiedCatalogRepository,
};
use serde_json::{json, Value};
use std::sync::Arc;

pub struct Setup {
    pub service: NatalCalculationService<
        CalculationRepository,
        CatalogRepository,
        ReferenceRepository,
        SwissEphemerisEngine,
    >,
    pub engine: SwissEphemerisEngine,
    pub repo: ReferenceRepository,
    pub version: i32,
    pub cusp_warning_orb_deg: f64,
}

impl Setup {
    pub async fn new() -> Self {
        let pool = crate::calculation_windows_guard::recipe_pool().await;
        let version = sqlx::query_scalar(
            "SELECT id FROM astral_reference_versions WHERE version = 'calculation_2026_v1'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let path = std::env::var_os("ASTRAL_EPHEMERIS_PATH").expect("Swiss files required");
        let engine = SwissEphemerisEngine::new(&path);
        let repo = ReferenceRepository::new(pool.clone());
        let cusp_warning_orb_deg = SimplifiedCatalogRepository::new(pool.clone())
            .simplified_catalog()
            .await
            .unwrap()
            .policy
            .cusp_warning_orb_deg;
        let service = NatalCalculationService::new(
            CalculationRepository::new(pool.clone()),
            CatalogRepository::new(pool),
            repo.clone(),
            Arc::new(SwissEphemerisEngine::new(path)),
            RuntimeOptions::default(),
        );
        Self {
            service,
            engine,
            repo,
            version,
            cusp_warning_orb_deg,
        }
    }

    pub fn request(
        &self,
        date: &str,
        location: bool,
        precision: Value,
    ) -> CandidateRequest<CandidateBirth> {
        serde_json::from_value(json!({
            "subject_label": null,
            "selection": {"astrology_profile": "traditional", "reference_version_id": self.version},
            "input": {"date": date, "precision": precision,
                "systems": {"zodiacal_reference_system": "tropical",
                    "coordinate_reference_system": "geocentric", "house_system": "placidus"},
                "location": location.then_some(json!({"latitude_deg":48.8566,"longitude_deg":2.3522}))
            }
        })).unwrap()
    }

    pub async fn prepare(
        &self,
        request: CandidateRequest<CandidateBirth>,
    ) -> PreparedCalculationWindow {
        let prepared = prepare_birth_candidate(&self.repo, &request).await.unwrap();
        let window = AstroSimplifiedNatalRequest::resolve_candidate_window(&prepared).unwrap();
        self.service
            .prepare_window(prepared, window, "basic")
            .await
            .unwrap()
    }
}

pub fn run_blocks(setup: &Setup, context: &PreparedCalculationWindow, size: u64) -> WindowSummary {
    let started = std::time::Instant::now();
    let mut peak_serialized_bytes = 0;
    context.check_sources(&setup.engine).unwrap();
    let mut total = WindowAccumulator::default();
    let count = context.window().total_seconds();
    for start in (0..count).step_by(size as usize) {
        let mut block = WindowAccumulator::default();
        for cursor in start..(start + size).min(count) {
            context
                .observe_second(&setup.engine, cursor, &mut block)
                .unwrap();
        }
        let encoded = serde_json::to_string(&block).unwrap();
        peak_serialized_bytes = peak_serialized_bytes.max(encoded.len());
        let restored: WindowAccumulator = serde_json::from_str(&encoded).unwrap();
        total.merge(restored).unwrap();
    }
    println!(
        "seconds={count} block={size} peak_block_json_bytes={peak_serialized_bytes} elapsed_ms={}",
        started.elapsed().as_millis()
    );
    total.finish().unwrap()
}

#[tokio::test]
async fn source_loss_and_replacement_are_detected_at_the_last_second() {
    let setup = Setup::new().await;
    let context = setup
        .prepare(setup.request(
            "1990-03-12",
            true,
            json!({"precision":"unknown","timezone":"Europe/Paris"}),
        ))
        .await;
    let source = std::path::PathBuf::from(std::env::var_os("ASTRAL_EPHEMERIS_PATH").unwrap());
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("tmp_target")
        .join(format!("astral-window-source-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&directory).unwrap();
    let mut files = Vec::new();
    for entry in std::fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        if entry.path().extension().is_some_and(|ext| ext == "se1") {
            let destination = directory.join(entry.file_name());
            std::fs::copy(entry.path(), &destination).unwrap();
            files.push(destination);
        }
    }
    let engine = SwissEphemerisEngine::new(&directory);
    let last = context.window().total_seconds() - 1;
    context
        .observe_second(&engine, last, &mut WindowAccumulator::default())
        .unwrap();
    let moon = directory.join("semo_18.se1");
    // Keep the original file open across both checks, as with a native cached file.
    let open_original = std::fs::File::open(&moon).unwrap();
    let original = std::fs::read(&moon).unwrap();
    std::fs::remove_file(&moon).unwrap();
    let missing = context.observe_second(&engine, last, &mut WindowAccumulator::default());
    std::fs::write(&moon, b"invalid ephemeris").unwrap();
    let replaced = context.observe_second(&engine, last, &mut WindowAccumulator::default());
    drop(open_original);
    std::fs::write(&moon, original).unwrap();
    for file in files {
        std::fs::remove_file(file).unwrap();
    }
    std::fs::remove_dir(directory).unwrap();
    assert!(missing.is_err(), "missing source accepted on final second");
    assert!(
        replaced.is_err(),
        "replaced source accepted on final second"
    );
}

#[tokio::test]
async fn local_geometry_survives_blocks_and_json() {
    let setup = Setup::new().await;
    let request = setup.request(
        "2000-01-01",
        true,
        json!({
            "precision":"approximate", "time":"12:00:01", "timezone":"UTC",
            "interval":{"start":"2000-01-01T12:00:00","end":"2000-01-01T12:00:03"}
        }),
    );
    let context = setup.prepare(request).await;
    let provenance = context.source_provenance(&setup.engine).unwrap();
    assert_eq!(provenance.len(), 2);
    assert_eq!(
        serde_json::to_value(provenance).unwrap(),
        serde_json::to_value(context.source_provenance(&setup.engine).unwrap()).unwrap()
    );
    let unavailable = SwissEphemerisEngine::new("tmp_target/p6-no-such-ephemeris-directory");
    assert!(context.source_provenance(&unavailable).is_err());
    let direct = run_blocks(&setup, &context, 3);
    let resumed = run_blocks(&setup, &context, 1);
    assert_eq!(
        serde_json::to_value(&direct).unwrap(),
        serde_json::to_value(&resumed).unwrap()
    );
    assert_eq!(direct.observed_seconds, 3);
    assert_eq!(
        direct
            .states
            .keys()
            .filter(|k| k.starts_with("cusp/"))
            .count(),
        12
    );
    assert!(direct.states.contains_key("lunar_phase"));
    let signs = AstroSimplifiedNatalRequest::present_window_signs(
        &direct,
        context.profile(),
        context.objects(),
        setup.cusp_warning_orb_deg,
    )
    .unwrap();
    assert!(!signs["facts"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn march_boundary_reference_positions() {
    let setup = Setup::new().await;
    let context = setup
        .prepare(setup.request(
            "2024-03-20",
            false,
            json!({
                "precision":"exact", "time":"00:00:00", "timezone":"UTC"
            }),
        ))
        .await;
    let bodies: Vec<_> = context.objects().iter().filter_map(|o| o.swe_id).collect();
    for raw in ["2024-03-19T10:00:00Z", "2024-03-21T11:59:59Z"] {
        let samples = setup
            .engine
            .geocentric_samples(raw.parse().unwrap(), &bodies)
            .unwrap();
        for object in context
            .objects()
            .iter()
            .filter(|o| o.code.eq_ignore_ascii_case("sun") || o.code.eq_ignore_ascii_case("moon"))
        {
            let sample = samples
                .positions
                .iter()
                .find(|p| Some(p.body) == object.swe_id)
                .unwrap();
            let slot =
                astral_calculator::astrology::zodiac::zodiac_slot_for_longitude(sample.longitude);
            println!(
                "{raw} {} {} {}",
                object.code,
                sample.longitude,
                context.profile().signs[(slot - 1) as usize].code
            );
        }
    }
}

#[tokio::test]
async fn intrinsic_facts_match_local_chart_without_local_claims() {
    let setup = Setup::new().await;
    let precision = json!({"precision":"exact", "time":"12:00:00", "timezone":"UTC"});
    let local = setup
        .prepare(setup.request("2000-01-01", true, precision.clone()))
        .await;
    let global = setup
        .prepare(setup.request("2000-01-01", false, precision))
        .await;
    let local = run_blocks(&setup, &local, 1);
    let global = run_blocks(&setup, &global, 1);
    assert!(!global
        .states
        .keys()
        .any(|key| key.starts_with("cusp/") || key.starts_with("accidental/")));
    assert!(!global.measures.keys().any(|key| key.ends_with("/altitude")));
    for (key, runs) in &global.states {
        if key.starts_with("essential/") || key.starts_with("chain/") || key == "lunar_phase" {
            assert_eq!(
                serde_json::to_value(runs).unwrap(),
                serde_json::to_value(&local.states[key]).unwrap(),
                "{key}"
            );
        }
    }
    assert!(global
        .states
        .keys()
        .any(|key| key.starts_with("essential/")));
}
