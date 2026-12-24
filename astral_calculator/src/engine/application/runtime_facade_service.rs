//! Module astral_calculator\src\engine\application\runtime_facade_service.rs du moteur astral_calculator.

use crate::application::ports::{NatalReferenceStore, ProjectionCatalog, ReferenceSystemResolver};
use crate::domain::{
    AccidentalDignityConditionReference, AnglePointReference, BasicPayload, HouseAxisReference,
    HouseReference, MotionStateReference, NatalChartInput,
};
use crate::engine::{
    build_engine_response, validate_and_resolve_request, validate_request_early,
    AstroEngineRequest, AstroEngineResponse, LLM_PROJECTION_CONTRACT_VERSION,
};
use crate::features::horoscope::application::HoroscopeCapability;
use crate::features::horoscope::{
    HoroscopeCalculationRequest, HoroscopeCalculationResponse, HoroscopePeriodCalculationRequest,
    HoroscopePeriodCalculationResponse,
};
use crate::features::natal::application::NatalCalculationCapability;
use crate::features::simplified::application::SimplifiedNatalCapability;
use crate::shared::error::RuntimeError;

use crate::features::simplified::{AstroSimplifiedNatalRequest, AstroSimplifiedNatalResponse};

/// Structure EngineFacadeService.
pub struct EngineFacadeService<N, S, H, L, R> {
    natal: N,
    simplified: S,
    horoscope: H,
    projections: L,
    references: R,
}

impl<N, S, H, L, R> EngineFacadeService<N, S, H, L, R>
where
    N: NatalCalculationCapability,
    S: SimplifiedNatalCapability,
    H: HoroscopeCapability,
    L: ProjectionCatalog,
    R: ReferenceSystemResolver + NatalReferenceStore + Clone,
{
    /// Fonction new.
    pub fn new(natal: N, simplified: S, horoscope: H, projections: L, references: R) -> Self {
        Self {
            natal,
            simplified,
            horoscope,
            projections,
            references,
        }
    }

    /// Fonction calculate_natal_engine.
    pub async fn calculate_natal_engine(
        &self,
        request: AstroEngineRequest,
    ) -> Result<AstroEngineResponse, RuntimeError> {
        validate_request_early(&request)?;

        let reference_version_id = self.references.default_reference_version_id().await?;
        let zodiacal_id = self
            .references
            .zodiacal_reference_system_id_by_key(&request.calculation.zodiacal_reference_system)
            .await?;
        let coordinate_id = self
            .references
            .coordinate_reference_system_id_by_key(&request.calculation.coordinate_reference_system)
            .await?;
        let house_system_id = self
            .references
            .house_system_id_by_code(&request.calculation.house_system)
            .await?;

        let resolved = validate_and_resolve_request(
            &request,
            reference_version_id,
            zodiacal_id,
            coordinate_id,
            house_system_id,
        )?;

        let profile = self
            .projections
            .llm_projection_profile(LLM_PROJECTION_CONTRACT_VERSION, &resolved.projection_level)
            .await?;
        let labels = self
            .load_engine_reference_labels(zodiacal_id, coordinate_id, house_system_id)
            .await?;
        let (audit, payload_catalog) = self
            .natal
            .calculate_basic_with_catalog(resolved.natal_input.clone())
            .await?;

        build_engine_response(
            &resolved,
            audit,
            self.natal.options(),
            &labels.zodiac_label,
            &labels.coordinate_label,
            &labels.house_system_label,
            &labels.house_references,
            &labels.house_axes,
            &labels.angle_points,
            &labels.motion_states,
            &labels.accidental_condition_definitions,
            &payload_catalog.essential_dignity_rules,
            &payload_catalog.projection_reason_definitions,
            &payload_catalog.projection_label_definitions,
            &profile,
        )
    }

    /// Fonction calculate_simplified_natal_engine.
    pub async fn calculate_simplified_natal_engine(
        &self,
        request: AstroSimplifiedNatalRequest,
        ephemeris_path: &std::path::Path,
    ) -> Result<AstroSimplifiedNatalResponse, RuntimeError> {
        self.simplified
            .calculate_simplified(request, ephemeris_path)
            .await
    }

    /// Fonction calculate_horoscope_daily_natal.
    pub async fn calculate_horoscope_daily_natal(
        &self,
        request: HoroscopeCalculationRequest,
    ) -> Result<HoroscopeCalculationResponse, RuntimeError> {
        self.calculate_horoscope_daily(request).await
    }

    /// Fonction calculate_horoscope_period_natal.
    pub async fn calculate_horoscope_period_natal(
        &self,
        request: HoroscopePeriodCalculationRequest,
    ) -> Result<HoroscopePeriodCalculationResponse, RuntimeError> {
        self.calculate_horoscope_period(request).await
    }

    /// Fonction calculate_horoscope_daily.
    pub async fn calculate_horoscope_daily(
        &self,
        request: HoroscopeCalculationRequest,
    ) -> Result<HoroscopeCalculationResponse, RuntimeError> {
        self.horoscope.calculate_daily(request).await
    }

    /// Fonction calculate_horoscope_period.
    pub async fn calculate_horoscope_period(
        &self,
        request: HoroscopePeriodCalculationRequest,
    ) -> Result<HoroscopePeriodCalculationResponse, RuntimeError> {
        self.horoscope.calculate_period(request).await
    }

    /// Fonction calculate_natal_basic.
    pub async fn calculate_natal_basic(
        &self,
        input: NatalChartInput,
    ) -> Result<BasicPayload, RuntimeError> {
        self.natal.calculate_basic(input).await
    }

    async fn load_engine_reference_labels(
        &self,
        zodiacal_id: i32,
        coordinate_id: i32,
        house_system_id: i32,
    ) -> Result<EngineReferenceLabels, RuntimeError> {
        Ok(EngineReferenceLabels {
            zodiac_label: self
                .references
                .zodiacal_reference_system_display_name(zodiacal_id)
                .await?,
            coordinate_label: self
                .references
                .coordinate_reference_system_display_name(coordinate_id)
                .await?,
            house_system_label: self.references.house_system(house_system_id).await?.name,
            house_references: self.references.house_references().await?,
            house_axes: self.references.house_axis_references().await?,
            angle_points: self.references.angle_point_references().await?,
            motion_states: self.references.motion_state_references().await?,
            accidental_condition_definitions: self
                .references
                .accidental_dignity_condition_references()
                .await?,
        })
    }
}

struct EngineReferenceLabels {
    zodiac_label: String,
    coordinate_label: String,
    house_system_label: String,
    house_references: Vec<HouseReference>,
    house_axes: Vec<HouseAxisReference>,
    angle_points: Vec<AnglePointReference>,
    motion_states: Vec<MotionStateReference>,
    accidental_condition_definitions: Vec<AccidentalDignityConditionReference>,
}

impl<N, S, H, L, R> EngineFacadeService<N, S, H, L, R>
where
    N: NatalCalculationCapability
        + crate::features::natal::application::natal_calculation_service::CandidateNatalCapability,
    S: SimplifiedNatalCapability,
    H: HoroscopeCapability,
    L: ProjectionCatalog,
    R: ReferenceSystemResolver + NatalReferenceStore + Clone,
{
    /// Read exact facts without requiring the editorial renderer.
    pub async fn calculate_natal_candidate_facts(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: crate::features::natal::application::natal_calculation_service::CandidateProjectionOptions,
    ) -> Result<crate::engine::facts::NatalFacts, RuntimeError> {
        build_candidate_facts(
            &self
                .natal
                .candidate_natal_facts(request, projection)
                .await?,
        )
    }

    /// Build the selected projection from the same verified candidate.
    pub async fn calculate_natal_candidate(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: crate::features::natal::application::natal_calculation_service::CandidateProjectionOptions,
        projection_level: &str,
        location_label: Option<&str>,
    ) -> Result<crate::engine::CandidateNatalResponse, RuntimeError> {
        if !matches!(projection_level, "compact" | "standard" | "rich" | "expert") {
            return Err(RuntimeError::InvalidEngineRequest(
                "invalid projection level".into(),
            ));
        }
        let profile = self
            .projections
            .llm_projection_profile(LLM_PROJECTION_CONTRACT_VERSION, projection_level)
            .await?;
        let language = projection.language_code.clone();
        let candidate = self.natal.candidate_natal(request, projection).await?;
        let input = &candidate.input;
        let labels = self
            .load_engine_reference_labels(
                input.zodiacal_reference_system_id,
                input.coordinate_reference_system_id,
                input.house_system_id,
            )
            .await?;
        let llm_payload = crate::engine::projection::build_llm_projection_natal_v1(
            &candidate.payload,
            &profile,
            &crate::engine::projection::LlmProjectionBuildContext {
                birth_location_label: location_label.unwrap_or(""),
                language_code: &language,
                zodiac_label: &labels.zodiac_label,
                coordinate_label: &labels.coordinate_label,
                house_system_label: &labels.house_system_label,
                house_axes: &labels.house_axes,
                projection_reason_definitions: &candidate.catalog.projection_reason_definitions,
                projection_label_definitions: &candidate.catalog.projection_label_definitions,
                house_references: &labels.house_references,
                angle_points: &labels.angle_points,
                motion_states: &labels.motion_states,
                accidental_condition_definitions: &labels.accidental_condition_definitions,
                essential_dignity_rules: &candidate.catalog.essential_dignity_rules,
            },
        )?;
        let contract_version = candidate
            .payload
            .chart_context
            .payload_contract
            .contract_version
            .clone();
        let calculation_result = crate::engine::EngineCalculationResult {
            status: "completed".into(),
            chart_calculation_id: candidate.chart_calculation_id,
            engine_version: self.natal.options().engine_version.clone(),
            ephemeris_version: self.natal.options().ephemeris_version.clone(),
            raw_payload_contract_version: contract_version.clone(),
            llm_projection_contract_version: LLM_PROJECTION_CONTRACT_VERSION.into(),
        };
        Ok(crate::engine::CandidateNatalResponse {
            calculation_result,
            facts: build_candidate_facts(&candidate.fact_data)?,
            audit_payload: crate::engine::EngineAuditPayload {
                contract_version,
                payload: candidate.payload,
            },
            llm_payload,
        })
    }
    /// Present only signs permitted by the selected interpretation profile.
    pub async fn calculate_simplified_candidate(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: crate::features::natal::application::natal_calculation_service::CandidateProjectionOptions,
    ) -> Result<crate::features::simplified::CandidateSimplifiedResponse<crate::engine::facts::NatalFacts>, RuntimeError>
    where
        S: crate::features::simplified::application::simplified_natal_service::CandidateSimplifiedCapability,
    {
        use crate::features::simplified::SimplifiedCalculatedFacts;
        let interpretation_profile = request
            .selection
            .interpretation_profile_code
            .clone()
            .filter(|code| !code.trim().is_empty())
            .ok_or_else(|| {
                RuntimeError::InvalidEngineRequest("interpretation profile required".into())
            })?;
        let selection = if request.input.location.is_some() {
            let (data, objects) = self.natal.candidate_sign_data(request, projection).await?;
            let selection = self
                .simplified
                .present_candidate(
                    Some(&data.chart.facts.positions),
                    None,
                    &objects,
                    None,
                    &interpretation_profile,
                )
                .await?;
            let facts = build_candidate_facts(&data)?;
            return Ok(
                crate::features::simplified::CandidateSimplifiedResponse::from_selection(
                    SimplifiedCalculatedFacts::Angular(facts),
                    selection,
                ),
            );
        } else {
            let (summary, profile, objects) =
                self.natal.candidate_sky_data(request, projection).await?;
            let selection = self
                .simplified
                .present_candidate(
                    None,
                    Some(&summary),
                    &objects,
                    Some(&profile),
                    &interpretation_profile,
                )
                .await?;
            (summary, selection)
        };
        Ok(
            crate::features::simplified::CandidateSimplifiedResponse::from_selection(
                SimplifiedCalculatedFacts::Sky(selection.0),
                selection.1,
            ),
        )
    }
}

fn build_candidate_facts(
    data: &crate::features::natal::application::natal_calculation_service::CandidateFactData,
) -> Result<crate::engine::facts::NatalFacts, RuntimeError> {
    crate::engine::facts::build_natal_facts(
        &data.chart,
        &data.profile,
        &data.evidence,
        &crate::engine::facts::NatalFactsContext {
            objects: &data.objects,
            references: &data.references,
            house_system: &data.house_system,
            essential_rules: &data.essential_rules,
            zodiacal_system_label: &data.zodiacal_label,
            coordinate_system_label: &data.coordinate_label,
            sect: &data.sect,
        },
    )
}

impl<N, S, H, L, R> EngineFacadeService<N, S, H, L, R>
where
    N: NatalCalculationCapability,
    S: SimplifiedNatalCapability,
    H: HoroscopeCapability + crate::features::horoscope::application::CandidateHoroscopeCapability,
    L: ProjectionCatalog,
    R: ReferenceSystemResolver + NatalReferenceStore + Clone,
{
    /// Calculate the complete daily view using the authenticated chart identity.
    pub async fn calculate_candidate_daily(
        &self,
        request: crate::domain::CandidateRequest<HoroscopeCalculationRequest>,
        offsets: &std::collections::HashMap<String, i32>,
        client_scope: &str,
    ) -> Result<
        crate::features::horoscope::application::CandidateHoroscopeResponse<
            HoroscopeCalculationResponse,
        >,
        RuntimeError,
    > {
        self.horoscope
            .candidate_daily(request, offsets, client_scope, self.natal.options())
            .await
    }

    /// Calculate the complete period view using the authenticated chart identity.
    pub async fn calculate_candidate_period(
        &self,
        request: crate::domain::CandidateRequest<HoroscopePeriodCalculationRequest>,
        client_scope: &str,
        house_system: Option<&str>,
    ) -> Result<
        crate::features::horoscope::application::CandidateHoroscopeResponse<
            HoroscopePeriodCalculationResponse,
        >,
        RuntimeError,
    > {
        self.horoscope
            .candidate_period(request, client_scope, self.natal.options(), house_system)
            .await
    }
}
