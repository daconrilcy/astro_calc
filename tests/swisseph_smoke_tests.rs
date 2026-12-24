#[cfg(feature = "swisseph-engine")]
#[test]
fn swiss_ephemeris_smoke() {
    use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
    use chrono::{TimeZone, Utc};
    let path = std::env::var_os("ASTRAL_EPHEMERIS_PATH")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .join("ephe/se-2026a")
        });
    let instant = Utc.with_ymd_and_hms(2024, 6, 15, 12, 0, 0).unwrap();
    let samples = SwissEphemerisEngine::new(path)
        .geocentric_samples(instant, &[0, 1])
        .unwrap();
    assert!(samples
        .positions
        .iter()
        .all(|p| p.longitude.is_finite() && p.longitude_speed.is_finite()));
}

#[cfg(not(feature = "swisseph-engine"))]
#[test]
fn swiss_ephemeris_smoke_feature_disabled() {
    assert!(!cfg!(feature = "swisseph-engine"));
}
