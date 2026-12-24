//! Module astral_calculator\src\shared\idempotency.rs du moteur astral_calculator.

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::domain::{NatalChartInput, RuntimeOptions};
use crate::shared::error::RuntimeError;

#[derive(Debug, Serialize)]
/// Structure StableIdempotencyDocument.
struct StableIdempotencyDocument<'a> {
    chart_type: &'static str,
    input: StableCalculationInput<'a>,
    client_idempotency_key: Option<&'a str>,
    reference_version_id: i32,
    calculation_profile_id: Option<i32>,
    engine_version: &'a str,
    ephemeris_version: &'a str,
    zodiacal_reference_system_id: i32,
    coordinate_reference_system_id: i32,
    house_system_id: i32,
    language_code: &'a str,
}

#[derive(Debug, Serialize)]
/// Structure StableCalculationInput.
struct StableCalculationInput<'a> {
    subject_label: &'a Option<String>,
    birth_datetime_utc: chrono::DateTime<chrono::Utc>,
    latitude_deg: f64,
    longitude_deg: f64,
    altitude_m: Option<f64>,
}

/// Fonction input_hash.
pub fn input_hash(input: &NatalChartInput) -> Result<String, RuntimeError> {
    sha256_json(&stable_calculation_input(input))
}

/// Fonction idempotency_key.
pub fn idempotency_key(
    input: &NatalChartInput,
    options: &RuntimeOptions,
) -> Result<String, RuntimeError> {
    let document = StableIdempotencyDocument {
        chart_type: "natal",
        input: stable_calculation_input(input),
        client_idempotency_key: input
            .client_idempotency_key
            .as_deref()
            .filter(|key| !key.trim().is_empty()),
        reference_version_id: input.reference_version_id,
        calculation_profile_id: input.calculation_profile_id,
        engine_version: &options.engine_version,
        ephemeris_version: &options.ephemeris_version,
        zodiacal_reference_system_id: input.zodiacal_reference_system_id,
        coordinate_reference_system_id: input.coordinate_reference_system_id,
        house_system_id: input.house_system_id,
        language_code: stable_language_code(input),
    };

    sha256_json(&document)
}

/// Fonction stable_calculation_input.
fn stable_calculation_input(input: &NatalChartInput) -> StableCalculationInput<'_> {
    StableCalculationInput {
        subject_label: &input.subject_label,
        birth_datetime_utc: input.birth_datetime_utc,
        latitude_deg: input.latitude_deg,
        longitude_deg: input.longitude_deg,
        altitude_m: input.altitude_m,
    }
}

/// Fonction stable_language_code.
fn stable_language_code(input: &NatalChartInput) -> &str {
    input
        .language_code
        .as_deref()
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .unwrap_or("en")
}

/// Fonction advisory_lock_key.
pub fn advisory_lock_key(idempotency_key: &str) -> i64 {
    let digest = Sha256::digest(idempotency_key.as_bytes());
    let mut bytes = [0_u8; 8];
    bytes.copy_from_slice(&digest[..8]);
    i64::from_be_bytes(bytes)
}

/// Fonction sha256_json.
fn sha256_json<T: Serialize>(value: &T) -> Result<String, RuntimeError> {
    let bytes = serde_json::to_vec(value)?;
    Ok(hex::encode(Sha256::digest(bytes)))
}

/// Identité des faits, indépendante de la langue et du produit éditorial.
pub fn candidate_fact_key(
    input: &NatalChartInput,
    identity: &crate::application::ports::CandidateFactIdentity,
    profile_version: &str,
    options: &RuntimeOptions,
    client_scope: &str,
    client_key: Option<&str>,
) -> Result<(String, String), RuntimeError> {
    let provenance = &identity.provenance;
    let hash = sha256_json(&(
        stable_calculation_input(input),
        input.reference_version_id,
        input.zodiacal_reference_system_id,
        input.coordinate_reference_system_id,
        input.house_system_id,
        identity.calculation_profile_version_id,
        profile_version,
        provenance,
        &options.engine_version,
        &options.ephemeris_version,
        client_scope,
    ))?;
    let key = match client_key.filter(|key| !key.trim().is_empty()) {
        Some(key) => sha256_json(&("natal_client_v2", client_scope, key))?,
        None => sha256_json(&("natal_facts_v2", &hash))?,
    };
    Ok((hash, key))
}
