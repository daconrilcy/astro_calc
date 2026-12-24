//! Module astral_calculator\src\features\simplified\application\simplified_natal_service.rs du moteur astral_calculator.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;

use crate::application::ports::{
    NatalReferenceStore, ReferenceSystemResolver, SimplifiedCatalogStore,
};
use crate::astrology::ephemeris::EphemerisEngine;
use crate::features::simplified::application::SimplifiedNatalCapability;
use crate::features::simplified::{
    calculate_simplified_natal, AstroSimplifiedNatalRequest, AstroSimplifiedNatalResponse,
};
use crate::shared::error::RuntimeError;

/// Structure SimplifiedNatalService.
pub struct SimplifiedNatalService<R, S, E> {
    references: R,
    catalogs: S,
    ephemeris: Arc<E>,
}

impl<R, S, E> SimplifiedNatalService<R, S, E>
where
    R: ReferenceSystemResolver + NatalReferenceStore,
    S: SimplifiedCatalogStore,
    E: EphemerisEngine,
{
    /// Fonction new.
    pub fn new(references: R, catalogs: S, ephemeris: Arc<E>) -> Self {
        Self {
            references,
            catalogs,
            ephemeris,
        }
    }

    /// Fonction calculate.
    pub async fn calculate(
        &self,
        request: AstroSimplifiedNatalRequest,
        ephemeris_path: &Path,
    ) -> Result<AstroSimplifiedNatalResponse, RuntimeError> {
        calculate_simplified_natal(
            &self.references,
            &self.catalogs,
            self.ephemeris.as_ref(),
            ephemeris_path,
            request,
        )
        .await
    }
}

#[async_trait]
impl<R, S, E> SimplifiedNatalCapability for SimplifiedNatalService<R, S, E>
where
    R: ReferenceSystemResolver + NatalReferenceStore + Send + Sync,
    S: SimplifiedCatalogStore + Send + Sync,
    E: EphemerisEngine + Send + Sync,
{
    async fn calculate_simplified(
        &self,
        request: AstroSimplifiedNatalRequest,
        ephemeris_path: &Path,
    ) -> Result<AstroSimplifiedNatalResponse, RuntimeError> {
        SimplifiedNatalService::calculate(self, request, ephemeris_path).await
    }
}

#[async_trait]
pub trait CandidateSimplifiedCapability: Send + Sync {
    async fn present_candidate(
        &self,
        positions: Option<&[crate::domain::ObjectPositionFact]>,
        summary: Option<&crate::astrology::uncertainty::WindowSummary>,
        objects: &[crate::domain::ChartObject],
        profile: Option<&crate::domain::CalculationProfileSnapshot>,
        interpretation_profile: &str,
    ) -> Result<crate::features::simplified::CandidateSimplifiedSelection, RuntimeError>;
}

#[async_trait]
impl<R, S, E> CandidateSimplifiedCapability for SimplifiedNatalService<R, S, E>
where
    R: ReferenceSystemResolver + NatalReferenceStore + Send + Sync,
    S: SimplifiedCatalogStore + Send + Sync,
    E: EphemerisEngine + Send + Sync,
{
    async fn present_candidate(
        &self,
        positions: Option<&[crate::domain::ObjectPositionFact]>,
        summary: Option<&crate::astrology::uncertainty::WindowSummary>,
        objects: &[crate::domain::ChartObject],
        profile: Option<&crate::domain::CalculationProfileSnapshot>,
        interpretation_profile: &str,
    ) -> Result<crate::features::simplified::CandidateSimplifiedSelection, RuntimeError> {
        use crate::features::simplified::{facts as signs, payload, resolve};
        let catalog = self.catalogs.simplified_catalog().await?;
        let exclusions = self.catalogs.profile_feature_exclusions().await?;
        let invalid = || RuntimeError::InvalidEngineRequest("invalid simplified fact scope".into());
        let (scope, collected) = match (positions, summary) {
            (Some(positions), None) => (
                resolve::ANGULAR_SCOPE,
                signs::collect_chart_sign_facts(positions, objects, &catalog)?,
            ),
            (None, Some(summary)) => (
                resolve::PLANETARY_SCOPE,
                signs::collect_summary_sign_facts(
                    summary,
                    profile.ok_or_else(invalid)?,
                    objects,
                    catalog.policy.cusp_warning_orb_deg,
                )?,
            ),
            _ => return Err(invalid()),
        };
        let llm_payload = payload::candidate_controls(
            &catalog,
            &exclusions,
            interpretation_profile,
            scope,
            &collected,
        )?;
        let limitations = if scope == resolve::PLANETARY_SCOPE {
            let code = "location_missing_for_ascendant_and_houses";
            let entry = catalog.limitation(code).ok_or_else(|| {
                RuntimeError::InvalidRuntimeTable("missing location limitation".into())
            })?;
            vec![crate::features::simplified::response::LimitationResponse {
                code: entry.code.clone(),
                severity: entry.severity.clone(),
                affects: crate::domain::SimplifiedCatalog::affected_features(entry),
            }]
        } else {
            Vec::new()
        };
        let precision = catalog
            .scope(scope)
            .ok_or_else(|| RuntimeError::InvalidRuntimeTable("missing simplified scope".into()))?;
        if catalog
            .input_precision(&precision.min_input_precision_code)
            .is_none()
        {
            return Err(RuntimeError::InvalidRuntimeTable(
                "missing simplified precision".into(),
            ));
        }
        let simplified_payload = payload::candidate_payload(
            scope,
            &precision.min_input_precision_code,
            &collected,
            &llm_payload,
        );
        Ok(crate::features::simplified::CandidateSimplifiedSelection {
            limitations,
            simplified_payload,
            computed_scope: scope.into(),
            sign_facts: collected.facts,
            ambiguous_facts: collected.ambiguous_facts,
            cusp_warnings: collected.cusp_warnings,
            llm_payload,
        })
    }
}
