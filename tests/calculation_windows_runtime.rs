use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use astral_calculator::application::ports::WindowAccess;
use astral_calculator::application::window_calculation::{
    hash_window_credential, WindowError, WindowPolicy, WindowProduct, WindowResponse,
};
use astral_calculator::astrology::ephemeris::{
    EphemerisEngine, GeocentricSamples, SwissEphemerisEngine,
};
use astral_calculator::bootstrap::env::runtime_options_from_env;
use astral_calculator::domain::{
    AspectDefinition, CalculatedChartFacts, CalculationReferenceData, CandidateBirth,
    CandidateRequest, ChartObject, HouseSystem, NatalChartInput,
};
use astral_calculator::runtime::build_window_service;
use astral_calculator::shared::error::RuntimeError;
use serde_json::json;
use tokio::sync::Notify;

#[tokio::test]
async fn maintenance_scrubs_and_purges_without_admission_or_sources() {
    use std::sync::atomic::AtomicI64;
    let admin = crate::calculation_windows_guard::recipe_pool().await;
    let schema = format!("p6_maintenance_{}", uuid::Uuid::new_v4().simple());
    sqlx::query(&format!("CREATE SCHEMA {schema}"))
        .execute(&admin)
        .await
        .unwrap();
    let migration =
        include_str!("../astral_calculator/src/infra/db/migrations/006_calculation_windows.sql")
            .replace("public.", &format!("{schema}."));
    sqlx::raw_sql(&migration).execute(&admin).await.unwrap();
    let search_path = format!("SET search_path TO {schema}, public");
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(4)
        .after_connect(move |connection, _| {
            let query = search_path.clone();
            Box::pin(async move {
                sqlx::query(&query).execute(connection).await?;
                Ok(())
            })
        })
        .connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let version: i32 = sqlx::query_scalar(
        "SELECT id FROM astral_reference_versions WHERE version='calculation_2026_v1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let now = Arc::new(AtomicI64::new(chrono::Utc::now().timestamp()));
    let scope = format!("maintenance-{}", uuid::Uuid::new_v4());
    let ephe = PathBuf::from(std::env::var("ASTRAL_EPHEMERIS_PATH").unwrap());
    let time = now.clone();
    let service = build_window_service(
        pool.clone(),
        SwissEphemerisEngine::new(ephe),
        runtime_options_from_env(),
        WindowPolicy::default(),
    )
    .with_clock(move || chrono::DateTime::from_timestamp(time.load(Ordering::Acquire), 0).unwrap());
    service
        .calculate(
            request(version),
            access(&scope),
            false,
            WindowProduct::Natal,
        )
        .await
        .unwrap();
    let scope_hash = access(&scope).scope_hash;
    let read = || async {
        sqlx::query_as::<_, (String, bool)>(
            "SELECT state, aggregate_json IS NULL FROM astral_calculation_windows WHERE scope_hash=$1",
        ).bind(&scope_hash).fetch_optional(&pool).await.unwrap()
    };
    let maintenance_time = now.clone();
    let maintenance = build_window_service(
        pool.clone(),
        SwissEphemerisEngine::new(PathBuf::from("missing-ephemeris")),
        runtime_options_from_env(),
        WindowPolicy::default(),
    )
    .with_clock(move || {
        chrono::DateTime::from_timestamp(maintenance_time.load(Ordering::Acquire), 0).unwrap()
    });
    now.fetch_add(25 * 3600, Ordering::AcqRel);
    maintenance.start_maintenance_with_interval(Duration::from_millis(10));
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if read().await == Some(("expired".into(), true)) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    now.fetch_add(24 * 3600, Ordering::AcqRel);
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if read().await.is_none() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    maintenance.shutdown();
    service.shutdown();
    pool.close().await;
    sqlx::query(&format!("DROP SCHEMA {schema} CASCADE"))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

struct Gate {
    first: AtomicBool,
    entered: Notify,
    released: Mutex<bool>,
    wake: Condvar,
}

impl Gate {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            first: AtomicBool::new(true),
            entered: Notify::new(),
            released: Mutex::new(false),
            wake: Condvar::new(),
        })
    }

    fn block_once(&self) {
        if !self.first.swap(false, Ordering::AcqRel) {
            return;
        }
        self.entered.notify_one();
        let guard = self.released.lock().unwrap();
        let _guard = self
            .wake
            .wait_timeout_while(guard, Duration::from_secs(30), |r| !*r)
            .unwrap();
    }

    fn release(&self) {
        *self.released.lock().unwrap() = true;
        self.wake.notify_all();
    }
}

struct GatedSwiss {
    swiss: SwissEphemerisEngine,
    gate: Arc<Gate>,
}

impl EphemerisEngine for GatedSwiss {
    fn geocentric_samples(
        &self,
        instant: chrono::DateTime<chrono::Utc>,
        bodies: &[i32],
    ) -> Result<GeocentricSamples, RuntimeError> {
        self.swiss.geocentric_samples(instant, bodies)
    }

    fn calculate_chart(
        &self,
        input: &NatalChartInput,
        objects: &[ChartObject],
        aspects: &[AspectDefinition],
        houses: &HouseSystem,
        references: &CalculationReferenceData,
    ) -> Result<CalculatedChartFacts, RuntimeError> {
        self.gate.block_once();
        self.swiss
            .calculate_chart(input, objects, aspects, houses, references)
    }
}

fn access(scope: &str) -> WindowAccess {
    WindowAccess {
        quota_by_secret: true,
        scope_hash: hash_window_credential("scope", scope),
        key_hash: hash_window_credential("key", "runtime"),
        secret_hash: Some(hash_window_credential(
            "secret",
            "0123456789abcdef0123456789abcdef",
        )),
    }
}

fn request(version: i32) -> CandidateRequest<CandidateBirth> {
    serde_json::from_value(json!({
        "selection": {"astrology_profile": "traditional", "reference_version_id": version},
        "input": {
            "date": "2000-01-01",
            "precision": {"precision": "approximate", "time": "12:00:00", "timezone": "UTC",
                "interval": {"start": "2000-01-01T12:00:00", "end": "2000-01-01T12:00:02"}},
            "location": {"latitude_deg": 48.8, "longitude_deg": 2.3},
            "systems": {"zodiacal_reference_system": "tropical",
                "coordinate_reference_system": "geocentric", "house_system": "placidus"}
        }
    }))
    .unwrap()
}

#[tokio::test]
async fn cancellation_keeps_native_capacity_and_resume_is_safe() {
    let pool = crate::calculation_windows_guard::recipe_pool().await;
    let version: i32 = sqlx::query_scalar(
        "SELECT id FROM astral_reference_versions WHERE version='calculation_2026_v1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let scope = format!("runtime-{}", std::process::id());
    let gate = Gate::new();
    let policy = WindowPolicy {
        max_native: 2,
        max_native_per_scope: 1,
        max_block_seconds: 1,
        timeout: Duration::from_secs(30),
        ..WindowPolicy::default()
    };
    let engine = GatedSwiss {
        swiss: SwissEphemerisEngine::new(PathBuf::from(
            std::env::var("ASTRAL_EPHEMERIS_PATH").unwrap(),
        )),
        gate: gate.clone(),
    };
    let service = Arc::new(build_window_service(
        pool.clone(),
        engine,
        runtime_options_from_env(),
        policy,
    ));
    let running = {
        let service = service.clone();
        let scope = scope.clone();
        tokio::spawn(async move {
            service
                .calculate(
                    request(version),
                    access(&scope),
                    false,
                    WindowProduct::Natal,
                )
                .await
        })
    };
    tokio::time::timeout(Duration::from_secs(15), gate.entered.notified())
        .await
        .unwrap();
    running.abort();
    let _ = running.await;
    assert!(matches!(
        service
            .calculate(request(version), access(&scope), true, WindowProduct::Natal)
            .await,
        Err(WindowError::Quota)
    ));
    let other_scope = format!("{scope}-other");
    assert!(matches!(
        service
            .calculate(
                request(version),
                access(&other_scope),
                false,
                WindowProduct::Natal
            )
            .await,
        Ok(WindowResponse::Progress {
            cursor: 1,
            total: 2,
            resume: true
        })
    ));
    gate.release();
    let mut response = None;
    for _ in 0..100 {
        match service
            .calculate(request(version), access(&scope), true, WindowProduct::Natal)
            .await
        {
            Err(WindowError::Quota | WindowError::GlobalQuota) => {
                tokio::time::sleep(Duration::from_millis(20)).await
            }
            result => {
                response = Some(result.unwrap());
                break;
            }
        }
    }
    assert!(matches!(
        response,
        Some(WindowResponse::Progress {
            cursor: 1,
            total: 2,
            resume: true
        })
    ));
    assert!(matches!(
        service
            .calculate(request(version), access(&scope), true, WindowProduct::Natal)
            .await
            .unwrap(),
        WindowResponse::Complete { .. }
    ));
    service.shutdown();
    assert!(matches!(
        service
            .calculate(request(version), access(&scope), true, WindowProduct::Natal)
            .await,
        Err(WindowError::Closed)
    ));
    sqlx::query("DELETE FROM astral_calculation_windows WHERE scope_hash IN ($1,$2)")
        .bind(access(&scope).scope_hash)
        .bind(access(&other_scope).scope_hash)
        .execute(&pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn deadline_and_shutdown_do_not_release_a_running_native_call() {
    let pool = crate::calculation_windows_guard::recipe_pool().await;
    let version: i32 = sqlx::query_scalar(
        "SELECT id FROM astral_reference_versions WHERE version='calculation_2026_v1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    for shutdown in [false, true] {
        let scope = format!("runtime-{}-{shutdown}", std::process::id());
        let gate = Gate::new();
        let policy = WindowPolicy {
            max_native: 1,
            max_native_per_scope: 2,
            max_block_seconds: 1,
            timeout: Duration::from_secs(if shutdown { 30 } else { 4 }),
            ..WindowPolicy::default()
        };
        let engine = GatedSwiss {
            swiss: SwissEphemerisEngine::new(PathBuf::from(
                std::env::var("ASTRAL_EPHEMERIS_PATH").unwrap(),
            )),
            gate: gate.clone(),
        };
        let service = Arc::new(build_window_service(
            pool.clone(),
            engine,
            runtime_options_from_env(),
            policy,
        ));
        let running = {
            let service = service.clone();
            let scope = scope.clone();
            tokio::spawn(async move {
                service
                    .calculate(
                        request(version),
                        access(&scope),
                        false,
                        WindowProduct::Natal,
                    )
                    .await
            })
        };
        tokio::time::timeout(Duration::from_secs(15), gate.entered.notified())
            .await
            .unwrap();
        if shutdown {
            service.shutdown();
            gate.release();
            assert!(matches!(running.await.unwrap(), Err(WindowError::Closed)));
        } else {
            assert!(matches!(running.await.unwrap(), Err(WindowError::Timeout)));
            assert!(matches!(
                service
                    .calculate(request(version), access(&scope), true, WindowProduct::Natal)
                    .await,
                Err(WindowError::GlobalQuota)
            ));
            gate.release();
            service.shutdown();
        }
        sqlx::query("DELETE FROM astral_calculation_windows WHERE scope_hash=$1")
            .bind(access(&scope).scope_hash)
            .execute(&pool)
            .await
            .unwrap();
    }
}
