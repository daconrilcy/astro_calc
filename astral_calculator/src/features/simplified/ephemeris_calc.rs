//! Adaptation des positions communes au parcours simplifié.

use crate::astrology::angles::normalize_degrees;
use crate::astrology::ephemeris::{EphemerisEngine, GeocentricSamples};
use crate::shared::error::RuntimeError;
use chrono::{DateTime, Utc};

/// Calcule ensemble les positions géocentriques, sans géométrie locale.
pub fn sample_positions<E: EphemerisEngine + ?Sized>(
    engine: &E,
    instant: DateTime<Utc>,
    bodies: &[i32],
) -> Result<GeocentricSamples, RuntimeError> {
    engine.geocentric_samples(instant, bodies)
}

/// Conserve l'ordre de première apparition.
pub fn dedupe_preserve_order(values: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    values
        .iter()
        .filter(|value| seen.insert((*value).clone()))
        .cloned()
        .collect()
}

/// Distance à la frontière zodiacale la plus proche.
pub fn distance_to_sign_boundary_deg(longitude_deg: f64) -> f64 {
    let within_sign = normalize_degrees(longitude_deg) % 30.0;
    within_sign.min(30.0 - within_sign)
}
