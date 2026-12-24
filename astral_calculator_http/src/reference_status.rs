//! Evalue l'etat des donnees de reference et des ephemerides pour le service HTTP.
//! Ces verifications alimentent les routes de readiness et les diagnostics exposes
//! aux consommateurs internes.

#[cfg(feature = "swisseph-engine")]
use astral_calculator::bootstrap::env::ephemeris_path_from_env;
use astral_calculator::infra::db::{
    catalog_repository::CatalogRepository, projection_repository::ProjectionRepository,
    reference_repository::ReferenceRepository,
};
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::PgPool;

/// Resume des verifications de disponibilite des references du moteur.
#[derive(Debug, Clone, Serialize)]
pub struct ReferenceStatus {
    pub status: String,
    pub checks: ReferenceChecks,
}

/// Detaille les points de controle utilises pour declarer le service pret.
#[derive(Debug, Clone, Serialize)]
pub struct ReferenceChecks {
    pub calculation_revision: bool,
    pub zodiac_signs: bool,
    pub planets: bool,
    pub houses: bool,
    pub aspects: bool,
    pub rulesets: bool,
    pub projection_labels: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ephemeris_path: Option<bool>,
    #[serde(default)]
    pub ephemeris_capabilities: Vec<astral_calculator::astrology::ephemeris::SourceCapability>,
}

/// Verifie en base et sur disque que les references minimales sont presentes.
pub async fn check_reference_status(pool: &PgPool) -> ReferenceStatus {
    let references = ReferenceRepository::new(pool.clone());
    let catalogs = CatalogRepository::new(pool.clone());
    let capabilities = tokio::task::spawn_blocking(ephemeris_capabilities)
        .await
        .unwrap_or_default();
    let planetary_ready = planetary_sources_ready(&capabilities);
    let admission_ready = ProjectionRepository::new(pool.clone())
        .projection_labels_ready()
        .await
        .unwrap_or(false);
    let mut checks = ReferenceChecks {
        calculation_revision: admission_ready,
        zodiac_signs: false,
        planets: false,
        houses: false,
        aspects: false,
        rulesets: false,
        projection_labels: admission_ready,
        ephemeris_path: Some(planetary_ready),
        ephemeris_capabilities: capabilities,
    };

    if let Ok(signs) = references.sign_references().await {
        checks.zodiac_signs = signs.len() == 12;
    }

    if let Ok(houses) = references.house_references().await {
        checks.houses = houses.len() == 12;
    }

    if let Ok(aspects) = references.aspect_definitions().await {
        checks.aspects = !aspects.is_empty();
    }

    check_versioned_references(&references, &catalogs, &mut checks).await;

    let ready = checks.calculation_revision
        && checks.zodiac_signs
        && checks.planets
        && checks.houses
        && checks.aspects
        && checks.rulesets
        && checks.projection_labels
        && checks.ephemeris_path.unwrap_or(false);

    ReferenceStatus {
        status: if ready { "ready" } else { "degraded" }.to_string(),
        checks,
    }
}

async fn check_versioned_references(
    references: &ReferenceRepository,
    catalogs: &CatalogRepository,
    checks: &mut ReferenceChecks,
) {
    if let Ok(reference_version_id) = references.default_reference_version_id().await {
        if let Ok(objects) = references.active_chart_objects(reference_version_id).await {
            checks.planets = !objects.is_empty();
        }

        if let Ok(profile) = catalogs
            .basic_product_scoring_profile("basic", "natal_structured_v14")
            .await
        {
            if let Ok(rules) = catalogs
                .essential_dignity_rule_references(
                    reference_version_id,
                    profile.essential_dignity_score_profile_id,
                )
                .await
            {
                checks.rulesets = !rules.is_empty();
            }
        }
    }
}

/// Verifie si les fichiers d'ephemerides attendus sont disponibles localement.
pub fn ephemeris_files_present() -> bool {
    planetary_sources_ready(&ephemeris_capabilities())
}

fn planetary_sources_ready(
    capabilities: &[astral_calculator::astrology::ephemeris::SourceCapability],
) -> bool {
    capabilities
        .iter()
        .filter(|probe| probe.body < 10)
        .fold(
            std::collections::BTreeMap::<&str, usize>::new(),
            |mut counts, probe| {
                if probe.available {
                    *counts.entry(&probe.date).or_default() += 1;
                }
                counts
            },
        )
        .values()
        .any(|count| *count == 10)
}

/// Décrit les capacités effectivement sondées, par date et corps.
pub fn ephemeris_capabilities() -> Vec<astral_calculator::astrology::ephemeris::SourceCapability> {
    #[cfg(feature = "swisseph-engine")]
    {
        astral_calculator::astrology::ephemeris::SwissEphemerisEngine::new(ephemeris_path_from_env())
            .source_capabilities()
    }
    #[cfg(not(feature = "swisseph-engine"))]
    Vec::new()
}

/// Indique si le resume de references signale un etat totalement pret.
pub fn is_ready(status: &ReferenceStatus) -> bool {
    status.status == "ready"
}

/// Verifie que la base repond a une requete minimale.
pub async fn database_ready(pool: &PgPool) -> bool {
    sqlx::query("SELECT 1").execute(pool).await.is_ok()
}

/// Construit le sous-ensemble de verifications expose dans les reponses HTTP.
pub fn reference_check_details(status: &ReferenceStatus) -> Value {
    json!({
        "calculation_revision": status.checks.calculation_revision,
        "zodiac_signs": status.checks.zodiac_signs,
        "planets": status.checks.planets,
        "houses": status.checks.houses,
        "aspects": status.checks.aspects,
        "rulesets": status.checks.rulesets,
        "projection_labels": status.checks.projection_labels,
        "ephemeris_path": status.checks.ephemeris_path.unwrap_or(false),
        "ephemeris_capabilities": status.checks.ephemeris_capabilities,
    })
}

/// Assemble le diagnostic global de readiness combine base et references.
pub fn readiness_report(db_ok: bool, status: &ReferenceStatus) -> Value {
    json!({
        "database": db_ok,
        "reference": reference_check_details(status),
    })
}

/// Retourne `Ok(())` seulement si la base et les references sont disponibles.
pub async fn ensure_ready(pool: &PgPool) -> Result<(), Value> {
    let db_ok = database_ready(pool).await;
    let status = check_reference_status(pool).await;
    if !db_ok || !is_ready(&status) {
        return Err(readiness_report(db_ok, &status));
    }
    Ok(())
}

/// Découverte du routeur candidat. Les sondes attestent uniquement leurs instants.
pub async fn calculation_capabilities(pool: &PgPool) -> Value {
    let references = ReferenceRepository::new(pool.clone());
    let profiles = references.published_calculation_profiles().await.ok();
    let zodiac = references.zodiacal_reference_systems().await.ok();
    let coordinates = references.coordinate_reference_systems().await.ok();
    let houses = references.house_systems().await.ok();
    let zodiac: Vec<_> = zodiac
        .into_iter()
        .flatten()
        .filter(|s| s.key == "tropical")
        .map(|s| s.key)
        .collect();
    let coordinates: Vec<_> = coordinates
        .into_iter()
        .flatten()
        .filter(|s| s.key == "geocentric")
        .map(|s| s.key)
        .collect();
    let houses: Vec<_> = houses
        .into_iter()
        .flatten()
        .filter(|s| {
            astral_calculator::astrology::validation::validate_system_codes(
                "tropical",
                "geocentric",
                &s.calculation_engine_code,
            )
            .is_ok()
        })
        .map(|s| s.code)
        .collect();
    let probes = tokio::task::spawn_blocking(ephemeris_capabilities)
        .await
        .unwrap_or_default();
    let mut coverage = Vec::new();
    if let Some(profiles) = &profiles {
        for profile in profiles {
            let Ok(objects) = references
                .active_chart_objects(profile.reference_version_id)
                .await
            else {
                continue;
            };
            let bodies: std::collections::BTreeSet<_> =
                objects.iter().filter_map(|o| o.swe_id).collect();
            if bodies.is_empty() {
                continue;
            }
            let dates: std::collections::BTreeSet<_> = probes
                .iter()
                .filter(|probe| probe.available && bodies.contains(&probe.body))
                .map(|probe| probe.date.clone())
                .collect();
            for date in dates {
                if bodies.iter().all(|body| {
                    probes
                        .iter()
                        .any(|probe| probe.date == date && probe.body == *body && probe.available)
                }) {
                    coverage.push(json!({"reference_version_id": profile.reference_version_id,
                        "profile_code": profile.profile_code, "date": date}));
                }
            }
        }
    }
    let available = cfg!(feature = "swisseph-engine")
        && !coverage.is_empty()
        && !zodiac.is_empty()
        && !coordinates.is_empty()
        && !houses.is_empty();
    let modes = if available {
        vec!["natal", "horoscope_daily_natal", "horoscope_period_natal"]
    } else {
        Vec::new()
    };
    json!({
        "calculation_types": modes,
        "astrology_profiles": profiles.as_deref().unwrap_or_default(),
        "systems": {"zodiacal_reference_systems": zodiac, "coordinate_reference_systems": coordinates,
            "house_systems": houses},
        "time_precisions": ["exact", "approximate", "unknown"],
        "ephemeris": {"engine": "swiss_ephemeris", "enabled": cfg!(feature = "swisseph-engine"),
            "coverage_kind": "sampled_instants", "coverage": coverage, "probes": probes},
        "references_available": profiles.is_some()
    })
}
