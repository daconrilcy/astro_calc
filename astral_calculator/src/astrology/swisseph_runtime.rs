#[cfg(feature = "swisseph-engine")]
use std::sync::{Mutex, OnceLock};

use crate::shared::error::RuntimeError;

#[cfg(feature = "swisseph-engine")]
pub(crate) fn with_swiss_ephemeris_lock<T>(
    f: impl FnOnce() -> Result<T, RuntimeError>,
) -> Result<T, RuntimeError> {
    let _guard = swiss_ephemeris_lock()
        .lock()
        .map_err(|_| RuntimeError::Ephemeris("Swiss Ephemeris lock poisoned".to_string()))?;
    f()
}

#[cfg(not(feature = "swisseph-engine"))]
#[allow(dead_code)]
pub(crate) fn with_swiss_ephemeris_lock<T>(
    f: impl FnOnce() -> Result<T, RuntimeError>,
) -> Result<T, RuntimeError> {
    f()
}

#[cfg(feature = "swisseph-engine")]
fn swiss_ephemeris_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

#[cfg(feature = "swisseph-engine")]
mod native;

#[cfg(feature = "swisseph-engine")]
pub(crate) fn with_session<T>(
    path: &std::path::Path,
    lon: f64,
    lat: f64,
    altitude: f64,
    f: impl FnOnce(&native::Session) -> Result<T, RuntimeError>,
) -> Result<T, RuntimeError> {
    with_swiss_ephemeris_lock(|| {
        let session = native::Session::open(path, lon, lat, altitude)?;
        f(&session)
    })
}

use crate::astrology::ephemeris::SwissEphemerisEngine;
use std::path::PathBuf;

/// Convention temporelle et position géocentrique brute, sans géométrie locale.
#[derive(Debug, Clone)]
pub struct GeocentricSample {
    pub body: i32,
    pub longitude: f64,
    pub latitude: f64,
    pub longitude_speed: f64,
    pub source_file: PathBuf,
    pub coverage_tt: (f64, f64),
    pub denum: i32,
}

/// Positions brutes calculées ensemble sous le verrou Swiss.
#[derive(Debug, Clone)]
pub struct GeocentricSamples {
    pub jd_tt: f64,
    pub jd_ut1: f64,
    pub positions: Vec<GeocentricSample>,
}

impl SwissEphemerisEngine {
    /// Calcule les positions géocentriques sans arrondi ni maisons.
    #[cfg(feature = "swisseph-engine")]
    pub fn geocentric_samples(
        &self,
        instant: chrono::DateTime<chrono::Utc>,
        bodies: &[i32],
    ) -> Result<GeocentricSamples, RuntimeError> {
        use crate::astrology::swisseph_runtime::with_session;
        with_session(self.ephemeris_path(), 0.0, 0.0, 0.0, |session| {
            let (jd_tt, jd_ut1) = session.time(instant)?;
            let positions = bodies
                .iter()
                .map(|&body| {
                    let p = session.position(jd_ut1, body, 0)?;
                    Ok(GeocentricSample {
                        body,
                        longitude: crate::astrology::angles::normalize_degrees(p.values[0]),
                        latitude: p.values[1],
                        longitude_speed: p.values[3],
                        source_file: p.file,
                        coverage_tt: p.coverage,
                        denum: p.denum,
                    })
                })
                .collect::<Result<Vec<_>, RuntimeError>>()?;
            Ok(GeocentricSamples {
                jd_tt,
                jd_ut1,
                positions,
            })
        })
    }
}

/// Capacité constatée par une sonde Swiss pour un corps et une date.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SourceCapability {
    pub date: String,
    pub body: i32,
    pub available: bool,
    pub reason: Option<String>,
}

impl SwissEphemerisEngine {
    /// Sonde chaque corps dans chaque série planétaire présente sur disque.
    #[cfg(feature = "swisseph-engine")]
    pub fn source_capabilities(&self) -> Vec<SourceCapability> {
        use chrono::{TimeZone, Utc};
        let mut blocks = Vec::new();
        if let Ok(entries) = std::fs::read_dir(self.ephemeris_path()) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if let Some(block) = name
                    .strip_prefix("sepl_")
                    .or_else(|| name.strip_prefix("semo_"))
                    .and_then(|s| s.strip_suffix(".se1"))
                    .and_then(|s| s.parse::<i32>().ok())
                {
                    blocks.push(block);
                }
            }
        }
        blocks.sort_unstable();
        blocks.dedup();
        let mut result = Vec::new();
        for block in blocks {
            let Some(year) = block
                .checked_mul(100)
                .and_then(|year| year.checked_add(100))
            else {
                continue;
            };
            let Some(date) = Utc.with_ymd_and_hms(year, 1, 1, 12, 0, 0).single() else {
                continue;
            };
            let probes = crate::astrology::swisseph_runtime::with_session(
                self.ephemeris_path(),
                0.0,
                0.0,
                0.0,
                |session| {
                    let (_, jd) = session.time(date)?;
                    Ok((0..10)
                        .chain(std::iter::once(swiss_eph::SE_CHIRON))
                        .map(|body| {
                            (
                                body,
                                session.position(jd, body, 0).err().map(|e| e.to_string()),
                            )
                        })
                        .collect::<Vec<_>>())
                },
            );
            let probes = probes.unwrap_or_else(|e| {
                (0..10)
                    .chain(std::iter::once(swiss_eph::SE_CHIRON))
                    .map(|body| (body, Some(e.to_string())))
                    .collect()
            });
            for (body, error) in probes {
                result.push(SourceCapability {
                    date: date.date_naive().to_string(),
                    body,
                    available: error.is_none(),
                    reason: error,
                });
            }
        }
        result
    }

    /// Vérifie la réponse native des maisons pour un système et un lieu.
    #[cfg(all(feature = "swisseph-engine", feature = "test-utils"))]
    pub fn probe_houses(
        &self,
        instant: chrono::DateTime<chrono::Utc>,
        latitude: f64,
        longitude: f64,
        system: u8,
    ) -> Result<(), RuntimeError> {
        crate::astrology::swisseph_runtime::with_session(
            self.ephemeris_path(),
            longitude,
            latitude,
            0.0,
            |session| {
                let (_, jd) = session.time(instant)?;
                session.houses(jd, latitude, longitude, system).map(|_| ())
            },
        )
    }

    /// Sonde volontairement le masque renvoyé par Swiss pour les tests d'adaptation.
    #[cfg(all(feature = "swisseph-engine", feature = "test-utils"))]
    pub fn probe_non_swiss_source(
        &self,
        instant: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), RuntimeError> {
        crate::astrology::swisseph_runtime::with_session(
            self.ephemeris_path(),
            0.0,
            0.0,
            0.0,
            |session| {
                let (_, jd) = session.time(instant)?;
                session
                    .position_with_flags(
                        jd,
                        swiss_eph::SE_SUN,
                        swiss_eph::SEFLG_SWIEPH | swiss_eph::SEFLG_SPEED,
                    )
                    .map(|_| ())
            },
        )
    }
}

#[cfg(feature = "swisseph-engine")]
pub(crate) fn probe_house_geometry(
    path: &std::path::Path,
    instant: chrono::DateTime<chrono::Utc>,
    latitude: f64,
    longitude: f64,
    system: u8,
) -> Result<(), crate::shared::error::RuntimeError> {
    with_session(path, longitude, latitude, 0.0, |session| {
        let (_, jd) = session.time(instant)?;
        session.houses(jd, latitude, longitude, system).map(|_| ())
    })
}
