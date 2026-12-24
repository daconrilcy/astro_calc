use std::path::{Path, PathBuf};
use std::process::Command;

use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
use astral_calculator::runtime::RuntimeError;
use chrono::{TimeZone, Utc};

fn instant(year: i32, month: u32, day: u32) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(year, month, day, 12, 0, 0).unwrap()
}

fn source_dir() -> PathBuf {
    std::env::var_os("ASTRAL_EPHEMERIS_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .join("ephe/se-2026a")
        })
}

#[test]
fn native_time_sources_and_geometry() {
    let engine = SwissEphemerisEngine::new(source_dir());
    let before = engine
        .geocentric_samples(instant(1900, 1, 1), &[0, 1])
        .unwrap();
    let after = engine
        .geocentric_samples(instant(2000, 1, 1), &[0, 1])
        .unwrap();
    assert!(before.jd_tt.is_finite() && before.jd_ut1.is_finite());
    let g = Utc.with_ymd_and_hms(1950, 3, 21, 2, 37, 0).unwrap();
    let g = engine.geocentric_samples(g, &[0]).unwrap();
    assert!((g.jd_tt - 2433361.6093635913).abs() < 1e-8);
    assert!((g.jd_ut1 - 2433361.609027778).abs() < 1e-8);
    assert!((after.jd_tt - 2451545.0007428704).abs() < 1e-8);
    assert!((after.jd_ut1 - 2451545.00000411).abs() < 1e-8);
    assert!(after.jd_tt > after.jd_ut1);
    assert_eq!(
        before.positions[0].source_file.file_name().unwrap(),
        "sepl_18.se1"
    );
    assert_eq!(
        after.positions[1].source_file.file_name().unwrap(),
        "semo_18.se1"
    );
    assert!(after
        .positions
        .iter()
        .all(|p| p.longitude.is_finite() && p.longitude_speed.is_finite()));
    assert!(matches!(
        engine.geocentric_samples(instant(1750, 1, 1), &[0]),
        Err(RuntimeError::EphemerisCoverage(_))
    ));
    assert!(matches!(
        engine.probe_houses(instant(2000, 1, 1), 69.65, 18.96, b'P'),
        Err(RuntimeError::InvalidHouseGeometry(_))
    ));
    let boundary = Utc.with_ymd_and_hms(1800, 1, 1, 0, 0, 0).unwrap();
    let moon = engine.geocentric_samples(boundary, &[1]).unwrap();
    assert_eq!(
        moon.positions[0].source_file.file_name().unwrap(),
        "semo_18.se1"
    );
    assert!(matches!(engine.geocentric_samples(boundary, &[0]),
        Err(RuntimeError::EphemerisCoverage(ref message)) if message.contains("sepl_12.se1")));
    for system in [b'G', b'g'] {
        assert!(matches!(
            engine.probe_houses(instant(2000, 1, 1), 69.65, 18.96, system),
            Err(RuntimeError::InvalidHouseGeometry(_))
        ));
    }
    for (year, expected) in [
        (1800, "sepl_12.se1"),
        (-100, "seplm06.se1"),
        (-1900, "seplm24.se1"),
    ] {
        let date = Utc
            .with_ymd_and_hms(year, if year == -1900 { 7 } else { 1 }, 1, 0, 0, 0)
            .unwrap();
        let error = engine.geocentric_samples(date, &[0]).unwrap_err();
        assert!(
            matches!(error, RuntimeError::EphemerisCoverage(_)),
            "{error}"
        );
        assert!(error.to_string().contains(expected), "{error}");
    }
    assert!(engine
        .probe_houses(instant(2000, 1, 1), 69.65, 18.96, b'W')
        .is_ok());
    // At series boundaries the native file can overlap the nominal series.
    for date in [
        instant(1799, 12, 31),
        instant(1800, 1, 1),
        instant(2399, 12, 31),
        instant(2400, 1, 1),
        instant(2999, 12, 31),
        instant(3000, 1, 1),
    ] {
        match engine.geocentric_samples(date, &[0, 1]) {
            Ok(samples) => assert!(samples
                .positions
                .iter()
                .all(|p| samples.jd_tt >= p.coverage_tt.0 && samples.jd_tt <= p.coverage_tt.1)),
            Err(RuntimeError::EphemerisUnavailable(_) | RuntimeError::EphemerisCoverage(_)) => (),
            Err(error) => panic!("unexpected boundary error: {error}"),
        }
    }
}

struct RecipeDir(PathBuf);
impl Drop for RecipeDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn child(dir: &Path, key: &str, expectation: &str, conflict: bool) -> String {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "calculation_ephemeris_native_sources::source_replay_in_new_processes",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("ASTRAL_EPHEMERIS_PATH", dir)
        .env("P3_SOURCE_KEY", key)
        .env("P3_SOURCE_EXPECT", expectation)
        .env_remove("SE_EPHE_PATH");
    if conflict {
        let separator = if cfg!(windows) { "a;b" } else { "a:b" };
        command.env("SE_EPHE_PATH", dir.join(separator).join(".."));
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "child failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| {
            line.split_once("P3_ID=")
                .map(|(_, id)| format!("P3_ID={id}"))
        })
        .unwrap_or_else(|| {
            panic!(
                "missing child marker: {}",
                String::from_utf8_lossy(&output.stdout)
            )
        })
}

#[test]
fn source_replay_in_new_processes() {
    if std::env::var_os("P3_SOURCE_KEY").is_some() {
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(source_replay_child());
        return;
    }
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    std::fs::create_dir_all(&root).unwrap();
    for (index, removed, expected) in [
        (0, "semo_18.se1", "semo_18.se1"),
        (1, "sepl_18.se1", "sepl_18.se1"),
        (2, "seas_24.se1", "ok"),
    ] {
        let dir = RecipeDir(root.join(format!("p3-t2-source-{}-{index}", std::process::id())));
        std::fs::create_dir(&dir.0).unwrap();
        for entry in std::fs::read_dir(source_dir()).unwrap().flatten() {
            if entry.path().extension().is_some_and(|ext| ext == "se1") {
                std::fs::copy(entry.path(), dir.0.join(entry.file_name())).unwrap();
            }
        }
        let key = format!("p3-t2-{}-{index}", std::process::id());
        let first = child(&dir.0, &key, "ok", false);
        assert!(!first.is_empty());
        assert_eq!(first, child(&dir.0, &key, "ok", false));
        std::fs::remove_file(dir.0.join(removed)).unwrap();
        if removed == "semo_18.se1" {
            let engine = SwissEphemerisEngine::new(&dir.0);
            std::fs::write(dir.0.join("sepl_2147483647.se1"), []).unwrap();
            let error = engine
                .geocentric_samples(instant(2000, 1, 1), &[0])
                .unwrap_err();
            assert!(error.to_string().contains("semo_18.se1"), "{error}");
            assert!(engine.source_capabilities().iter().any(|c| c.body == 0
                && c.date == "1900-01-01"
                && !c.available
                && c.reason.as_ref().is_some_and(|r| r.contains("semo_18.se1"))));
        }
        let separator = if cfg!(windows) { "a;b" } else { "a:b" };
        std::fs::create_dir(dir.0.join(separator)).unwrap();

        let replay = child(&dir.0, &key, expected, false);
        if expected == "ok" {
            assert_eq!(first, replay);
        }
        child(&dir.0, &key, "conflict", true);
    }
    let dir = RecipeDir(root.join(format!("p3-t2-asteroids-only-{}", std::process::id())));
    std::fs::create_dir(&dir.0).unwrap();
    std::fs::copy(source_dir().join("seas_24.se1"), dir.0.join("seas_24.se1")).unwrap();
    let engine = SwissEphemerisEngine::new(&dir.0);
    assert!(matches!(
        engine.geocentric_samples(instant(2000, 1, 1), &[0, 1]),
        Err(RuntimeError::EphemerisUnavailable(_))
    ));
    assert!(matches!(engine.probe_non_swiss_source(instant(2000, 1, 1)),
        Err(RuntimeError::EphemerisUnavailable(ref message)) if message.contains("flags 260")));
}

async fn source_replay_child() {
    let key = std::env::var("P3_SOURCE_KEY").unwrap();
    use astral_calculator::bootstrap::db::connect_from_env;
    use astral_calculator::domain::{
        AstrologyProfile, CandidateBirth, CandidateLocation, CandidateRequest, CandidateSelection,
        CandidateSystems, CivilPrecision, RuntimeOptions,
    };
    use astral_calculator::features::natal::application::natal_calculation_service::CandidateProjectionOptions;
    use astral_calculator::features::natal::application::NatalCalculationService;
    use astral_calculator::infra::db::{
        calculation_repository::CalculationRepository, catalog_repository::CatalogRepository,
        reference_repository::ReferenceRepository,
    };
    use std::sync::Arc;
    let pool = connect_from_env().await.unwrap();
    let version: i32 = sqlx::query_scalar(
        "SELECT id FROM astral_reference_versions WHERE version = 'calculation_2026_v1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let input = CandidateRequest {
        subject_label: Some("P3 source".into()),
        selection: CandidateSelection {
            astrology_profile: AstrologyProfile::Traditional,
            reference_version_id: version,
            interpretation_profile_code: None,
            predictive_profile_code: None,
        },
        input: CandidateBirth {
            date: instant(2000, 1, 1).date_naive(),
            precision: CivilPrecision::Exact {
                time: instant(2000, 1, 1).time(),
                timezone: "UTC".into(),
                utc_offset_seconds: Some(0),
            },
            location: Some(CandidateLocation {
                latitude_deg: 48.8566,
                longitude_deg: 2.3522,
            }),
            systems: CandidateSystems {
                zodiacal_reference_system: "tropical".into(),
                coordinate_reference_system: "geocentric".into(),
                house_system: "placidus".into(),
            },
        },
    };
    let projection = CandidateProjectionOptions {
        client_scope: "p3-source".into(),
        product_code: "basic".into(),
        language_code: "en".into(),
        client_idempotency_key: Some(key),
    };
    let service = NatalCalculationService::new(
        CalculationRepository::new(pool.clone()),
        CatalogRepository::new(pool.clone()),
        ReferenceRepository::new(pool),
        Arc::new(SwissEphemerisEngine::new(source_dir())),
        RuntimeOptions::default(),
    );
    let result = service.calculate_candidate(input, projection).await;
    let expected = std::env::var("P3_SOURCE_EXPECT").unwrap();
    if expected == "ok" {
        println!("P3_ID={}", result.unwrap().chart_calculation_id);
    } else {
        let error = result.unwrap_err();
        assert!(
            matches!(error, RuntimeError::EphemerisUnavailable(_)),
            "{error}"
        );
        let diagnostic = if expected == "conflict" {
            "SE_EPHE_PATH"
        } else {
            &expected
        };
        assert!(error.to_string().contains(diagnostic), "{error}");
        println!("P3_ID=refused");
    }
}

#[cfg(unix)]
#[test]
fn moon_rejects_planetary_file_outside_root() {
    use std::os::unix::fs::symlink;
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    std::fs::create_dir_all(&root).unwrap();
    let recipe = RecipeDir(root.join(format!("p3-c3-link-{}", std::process::id())));
    std::fs::create_dir(&recipe.0).unwrap();
    let inside = recipe.0.join("inside");
    let outside = recipe.0.join("outside");
    std::fs::create_dir(&inside).unwrap();
    std::fs::create_dir(&outside).unwrap();
    std::fs::copy(source_dir().join("semo_18.se1"), inside.join("semo_18.se1")).unwrap();
    std::fs::copy(
        source_dir().join("sepl_18.se1"),
        outside.join("sepl_18.se1"),
    )
    .unwrap();
    symlink(outside.join("sepl_18.se1"), inside.join("sepl_18.se1")).unwrap();
    let error = SwissEphemerisEngine::new(&inside)
        .geocentric_samples(instant(2000, 1, 1), &[1])
        .unwrap_err();
    assert!(
        matches!(error, RuntimeError::EphemerisUnavailable(_)),
        "{error}"
    );
    assert!(
        error.to_string().contains("unexpected source file"),
        "{error}"
    );
}
