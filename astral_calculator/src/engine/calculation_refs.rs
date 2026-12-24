//! Module astral_calculator\src\engine\calculation_refs.rs du moteur astral_calculator.

use std::collections::HashMap;

use crate::application::ports::ReferenceSystemCatalog;

/// Fonction zodiacal_reference_system_key_from_env.
pub async fn zodiacal_reference_system_key_from_env<R>(repository: &R) -> Result<String, String>
where
    R: ReferenceSystemCatalog,
{
    reference_key_from_env(
        "ASTRAL_ZODIACAL_REFERENCE_SYSTEM",
        "ASTRAL_ZODIACAL_REFERENCE_SYSTEM_ID",
        zodiac_key_by_id(repository).await?,
        "tropical",
    )
}

/// Fonction coordinate_reference_system_key_from_env.
pub async fn coordinate_reference_system_key_from_env<R>(repository: &R) -> Result<String, String>
where
    R: ReferenceSystemCatalog,
{
    reference_key_from_env(
        "ASTRAL_COORDINATE_REFERENCE_SYSTEM",
        "ASTRAL_COORDINATE_REFERENCE_SYSTEM_ID",
        coordinate_key_by_id(repository).await?,
        "geocentric",
    )
}

/// Fonction house_system_code_from_env.
pub async fn house_system_code_from_env<R>(repository: &R) -> Result<String, String>
where
    R: ReferenceSystemCatalog,
{
    reference_key_from_env(
        "ASTRAL_HOUSE_SYSTEM",
        "ASTRAL_HOUSE_SYSTEM_ID",
        house_code_by_id(repository).await?,
        "placidus",
    )
}

/// Fonction reference_key_from_env.
fn reference_key_from_env(
    key_var: &str,
    id_var: &str,
    id_map: HashMap<i32, String>,
    default: &str,
) -> Result<String, String> {
    let id = reference_id_from_env(key_var, id_var, invert_map(&id_map), default)?;
    id_map
        .get(&id)
        .cloned()
        .ok_or_else(|| format!("reference id {id} missing"))
}

/// Fonction invert_map.
fn invert_map(id_to_key: &HashMap<i32, String>) -> HashMap<String, i32> {
    id_to_key
        .iter()
        .map(|(id, key)| (key.clone(), *id))
        .collect()
}

/// Fonction zodiacal_reference_system_id_from_env.
pub async fn zodiacal_reference_system_id_from_env<R>(repository: &R) -> Result<i32, String>
where
    R: ReferenceSystemCatalog,
{
    reference_id_from_env(
        "ASTRAL_ZODIACAL_REFERENCE_SYSTEM",
        "ASTRAL_ZODIACAL_REFERENCE_SYSTEM_ID",
        invert_map(&zodiac_key_by_id(repository).await?),
        "tropical",
    )
}

/// Fonction coordinate_reference_system_id_from_env.
pub async fn coordinate_reference_system_id_from_env<R>(repository: &R) -> Result<i32, String>
where
    R: ReferenceSystemCatalog,
{
    reference_id_from_env(
        "ASTRAL_COORDINATE_REFERENCE_SYSTEM",
        "ASTRAL_COORDINATE_REFERENCE_SYSTEM_ID",
        invert_map(&coordinate_key_by_id(repository).await?),
        "geocentric",
    )
}

/// Fonction house_system_id_from_env.
pub async fn house_system_id_from_env<R>(repository: &R) -> Result<i32, String>
where
    R: ReferenceSystemCatalog,
{
    reference_id_from_env(
        "ASTRAL_HOUSE_SYSTEM",
        "ASTRAL_HOUSE_SYSTEM_ID",
        invert_map(&house_code_by_id(repository).await?),
        "placidus",
    )
}

/// Fonction reference_id_from_env.
fn reference_id_from_env(
    key_var: &str,
    id_var: &str,
    key_map: HashMap<String, i32>,
    default_key: &str,
) -> Result<i32, String> {
    let key = std::env::var(key_var)
        .ok()
        .filter(|value| !value.trim().is_empty());
    let key_id = key
        .as_deref()
        .map(|value| {
            key_map
                .get(value.trim())
                .copied()
                .ok_or_else(|| format!("{key_var}={value} has no matching entry in database"))
        })
        .transpose()?;
    let explicit_id = std::env::var(id_var)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .map(|value| {
            value
                .trim()
                .parse::<i32>()
                .map_err(|error| format!("{id_var} is invalid: {error}"))
        })
        .transpose()?;
    if let (Some(key_id), Some(id)) = (key_id, explicit_id) {
        if key_id != id {
            return Err(format!("{key_var} and {id_var} refer to different entries"));
        }
    }
    let id = key_id
        .or(explicit_id)
        .or_else(|| key_map.get(default_key).copied())
        .ok_or_else(|| {
            format!("default reference {default_key} has no matching entry in database")
        })?;
    key_map
        .values()
        .any(|value| *value == id)
        .then_some(id)
        .ok_or_else(|| format!("{id_var}={id} has no matching entry in database"))
}

/// Fonction zodiac_key_by_id.
async fn zodiac_key_by_id<R>(repository: &R) -> Result<HashMap<i32, String>, String>
where
    R: ReferenceSystemCatalog,
{
    let rows = repository
        .zodiacal_reference_systems()
        .await
        .map_err(|err| err.to_string())?;
    Ok(rows.into_iter().map(|row| (row.id, row.key)).collect())
}

/// Fonction coordinate_key_by_id.
async fn coordinate_key_by_id<R>(repository: &R) -> Result<HashMap<i32, String>, String>
where
    R: ReferenceSystemCatalog,
{
    let rows = repository
        .coordinate_reference_systems()
        .await
        .map_err(|err| err.to_string())?;
    Ok(rows.into_iter().map(|row| (row.id, row.key)).collect())
}

/// Fonction house_code_by_id.
async fn house_code_by_id<R>(repository: &R) -> Result<HashMap<i32, String>, String>
where
    R: ReferenceSystemCatalog,
{
    let rows = repository
        .house_systems()
        .await
        .map_err(|err| err.to_string())?;
    Ok(rows.into_iter().map(|row| (row.id, row.code)).collect())
}
