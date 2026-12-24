//! Module astral_calculator\src\features\horoscope\application\horoscope_service.rs du moteur astral_calculator.

use chrono::{DateTime, Utc};
use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;

use crate::application::chart_context::load_chart_context;
use crate::application::chart_context::ChartContextData;
use crate::application::ports::{
    HoroscopeCatalog, NatalCalculationStore, NatalReferenceStore, ReferenceSystemResolver,
};
use crate::application::transient_chart::calculate_transient_chart_facts;
use crate::astrology::ephemeris::EphemerisEngine;
use crate::features::horoscope::application::HoroscopeCapability;
use crate::features::horoscope::{
    calculate_horoscope_daily_from_transits, normalize_horoscope_period_request_utc,
    try_calculate_horoscope_period_from_transits_with_aspects, HoroscopeCalculationRequest,
    HoroscopeCalculationResponse, HoroscopePeriodCalculationRequest,
    HoroscopePeriodCalculationResponse, HoroscopeSignalThemeMapping, HoroscopeSupportedObject,
};
use crate::shared::error::RuntimeError;

/// Structure HoroscopeService.
pub struct HoroscopeService<C, H, R, E> {
    calculations: C,
    horoscope: H,
    references: R,
    ephemeris: Arc<E>,
}

impl<C, H, R, E> HoroscopeService<C, H, R, E>
where
    C: crate::application::chart_context::CandidateChartReader
        + crate::application::ports::CandidateChartStore,
    R: crate::application::ports::CalculationProfileReader + NatalReferenceStore,
    E: EphemerisEngine + Send + Sync + 'static,
{
    /// Contrôle un thème lié avant son emploi par un horoscope candidat.
    pub async fn load_validated_candidate(
        &self,
        id: i32,
        selection: &crate::domain::CandidateSelection,
        options: &crate::domain::RuntimeOptions,
        client_scope: &str,
    ) -> Result<crate::application::ports::StoredCandidateChart, RuntimeError> {
        crate::application::chart_context::load_validated_linked_candidate(
            &self.calculations,
            &self.references,
            self.ephemeris.clone(),
            id,
            selection,
            options,
            client_scope,
        )
        .await
    }
}

impl<C, H, R, E> HoroscopeService<C, H, R, E>
where
    C: NatalCalculationStore,
    H: HoroscopeCatalog,
    R: ReferenceSystemResolver + NatalReferenceStore,
    E: EphemerisEngine,
{
    /// Fonction new.
    pub fn new(calculations: C, horoscope: H, references: R, ephemeris: Arc<E>) -> Self {
        Self {
            calculations,
            horoscope,
            references,
            ephemeris,
        }
    }

    /// Fonction calculate_daily.
    pub async fn calculate_daily(
        &self,
        request: HoroscopeCalculationRequest,
    ) -> Result<HoroscopeCalculationResponse, RuntimeError> {
        let runtime = self
            .load_horoscope_runtime_context(&request.chart_calculation_id)
            .await?;
        let transit_slots = self.build_daily_transit_slots(&request, &runtime).await?;
        Ok(calculate_horoscope_daily_from_transits(
            request,
            &runtime.natal_positions,
            &transit_slots,
            runtime.max_major_aspect_orb_deg,
            &runtime.aspect_definitions,
            &runtime.theme_mappings,
        ))
    }

    /// Fonction calculate_period.
    pub async fn calculate_period(
        &self,
        request: HoroscopePeriodCalculationRequest,
    ) -> Result<HoroscopePeriodCalculationResponse, RuntimeError> {
        let request = normalize_horoscope_period_request_utc(request).map_err(|err| {
            RuntimeError::InvalidEngineRequest(format!(
                "invalid horoscope period UTC normalization: {err}"
            ))
        })?;
        let runtime = self
            .load_horoscope_runtime_context(&request.chart_calculation_id)
            .await?;
        let transit_snapshots = self
            .build_period_transit_snapshots(&request, &runtime)
            .await?;
        try_calculate_horoscope_period_from_transits_with_aspects(
            request,
            &runtime.natal_positions,
            &transit_snapshots,
            runtime.max_major_aspect_orb_deg,
            &runtime.aspect_definitions,
            &runtime.theme_mappings,
        )
    }
}

#[async_trait]
impl<C, H, R, E> HoroscopeCapability for HoroscopeService<C, H, R, E>
where
    C: NatalCalculationStore + Send + Sync,
    H: HoroscopeCatalog + Send + Sync,
    R: ReferenceSystemResolver + NatalReferenceStore + Send + Sync,
    E: EphemerisEngine + Send + Sync,
{
    async fn calculate_daily(
        &self,
        request: HoroscopeCalculationRequest,
    ) -> Result<HoroscopeCalculationResponse, RuntimeError> {
        HoroscopeService::calculate_daily(self, request).await
    }

    async fn calculate_period(
        &self,
        request: HoroscopePeriodCalculationRequest,
    ) -> Result<HoroscopePeriodCalculationResponse, RuntimeError> {
        HoroscopeService::calculate_period(self, request).await
    }
}

fn filter_supported_transit_positions(
    positions: Vec<crate::domain::ObjectPositionFact>,
    supported_objects: &[HoroscopeSupportedObject],
) -> Vec<crate::domain::ObjectPositionFact> {
    let supported_codes = supported_objects
        .iter()
        .map(|object| object.object_code.as_str())
        .collect::<HashSet<_>>();
    let mut filtered = positions
        .into_iter()
        .filter(|position| supported_codes.contains(position.object_code.as_str()))
        .collect::<Vec<_>>();
    filtered.sort_by(|left, right| {
        supported_weight(right.object_code.as_str(), supported_objects).total_cmp(
            &supported_weight(left.object_code.as_str(), supported_objects),
        )
    });
    filtered
}

fn supported_weight(code: &str, supported_objects: &[HoroscopeSupportedObject]) -> f64 {
    supported_objects
        .iter()
        .find(|object| object.object_code == code)
        .map(|object| object.weight)
        .unwrap_or(0.0)
}

struct HoroscopeRuntimeContext {
    natal_positions: Vec<crate::domain::ObjectPositionFact>,
    natal_input: crate::domain::NatalChartInput,
    chart_context: ChartContextData,
    supported_objects: Vec<HoroscopeSupportedObject>,
    theme_mappings: Vec<HoroscopeSignalThemeMapping>,
    aspect_definitions: Vec<crate::domain::AspectDefinition>,
    max_major_aspect_orb_deg: f64,
}

impl<C, H, R, E> HoroscopeService<C, H, R, E>
where
    C: NatalCalculationStore,
    H: HoroscopeCatalog,
    R: ReferenceSystemResolver + NatalReferenceStore,
    E: EphemerisEngine,
{
    async fn load_horoscope_runtime_context(
        &self,
        chart_calculation_id: &str,
    ) -> Result<HoroscopeRuntimeContext, RuntimeError> {
        let chart_calculation_id = chart_calculation_id.parse::<i32>().map_err(|_| {
            RuntimeError::InvalidEngineRequest(
                "horoscope chart_calculation_id must be an integer".to_string(),
            )
        })?;
        let natal_positions = self
            .calculations
            .positions_for_payload(chart_calculation_id)
            .await?;
        if natal_positions.is_empty() {
            return Err(RuntimeError::InvalidEngineRequest(
                "horoscope requires persisted natal positions".to_string(),
            ));
        }
        let natal_input = self
            .calculations
            .natal_input_for_calculation(chart_calculation_id)
            .await?;
        let chart_context = load_chart_context(
            &self.references,
            natal_input.reference_version_id,
            natal_input.house_system_id,
        )
        .await?;
        let supported_objects = self.horoscope.horoscope_supported_objects().await?;
        if supported_objects.is_empty() {
            return Err(RuntimeError::InvalidRuntimeTable(
                "missing active horoscope_supported_objects".to_string(),
            ));
        }
        let theme_mappings = self.horoscope.horoscope_signal_theme_mappings().await?;
        if theme_mappings.is_empty() {
            return Err(RuntimeError::InvalidRuntimeTable(
                "missing horoscope_signal_theme_mappings".to_string(),
            ));
        }
        let aspect_definitions = chart_context.aspect_definitions.clone();
        let max_major_aspect_orb_deg = self
            .horoscope
            .horoscope_orb_weight_bands()
            .await?
            .into_iter()
            .map(|band| band.max_orb_deg)
            .fold(0.0, f64::max);
        Ok(HoroscopeRuntimeContext {
            natal_positions,
            natal_input,
            chart_context,
            supported_objects,
            theme_mappings,
            aspect_definitions,
            max_major_aspect_orb_deg,
        })
    }

    async fn build_daily_transit_slots(
        &self,
        request: &HoroscopeCalculationRequest,
        runtime: &HoroscopeRuntimeContext,
    ) -> Result<Vec<(String, Vec<crate::domain::ObjectPositionFact>)>, RuntimeError> {
        self.build_transit_runtime(
            request
                .slots
                .iter()
                .map(|slot| (slot.slot_code.as_str(), slot.reference_local_time.as_str())),
            &request.period.date,
            &request.period.timezone,
            "horoscope_daily_transit",
            &runtime.natal_input,
            &runtime.chart_context,
            &runtime.supported_objects,
        )
        .await
    }

    async fn build_period_transit_snapshots(
        &self,
        request: &HoroscopePeriodCalculationRequest,
        runtime: &HoroscopeRuntimeContext,
    ) -> Result<Vec<(String, Vec<crate::domain::ObjectPositionFact>)>, RuntimeError> {
        self.build_transit_runtime(
            request.scan_plan.snapshots.iter().map(|snapshot| {
                (
                    snapshot.snapshot_key.as_str(),
                    snapshot.reference_datetime_utc.as_str(),
                )
            }),
            "",
            "",
            "horoscope_period_transit",
            &runtime.natal_input,
            &runtime.chart_context,
            &runtime.supported_objects,
        )
        .await
    }

    async fn build_transit_runtime<'a, I>(
        &self,
        items: I,
        date: &str,
        timezone: &str,
        transit_source: &'static str,
        natal_input: &crate::domain::NatalChartInput,
        chart_context: &ChartContextData,
        supported_objects: &[HoroscopeSupportedObject],
    ) -> Result<Vec<(String, Vec<crate::domain::ObjectPositionFact>)>, RuntimeError>
    where
        I: IntoIterator<Item = (&'a str, &'a str)>,
    {
        let mut transit_items = Vec::new();
        for (key, reference_local_time) in items {
            let reference_datetime_utc = if transit_source == "horoscope_daily_transit" {
                let reference_datetime_utc = crate::shared::time::reference_datetime_utc(
                    date,
                    timezone,
                    reference_local_time,
                )
                .ok_or_else(|| {
                    RuntimeError::InvalidEngineRequest(format!(
                        "invalid horoscope daily slot reference time {reference_local_time}"
                    ))
                })?;
                DateTime::parse_from_rfc3339(&reference_datetime_utc)
                    .map_err(|err| {
                        RuntimeError::InvalidEngineRequest(format!(
                            "invalid horoscope daily slot UTC: {err}"
                        ))
                    })?
                    .with_timezone(&Utc)
            } else {
                DateTime::parse_from_rfc3339(reference_local_time)
                    .map_err(|err| {
                        RuntimeError::InvalidEngineRequest(format!(
                            "invalid horoscope period snapshot UTC: {err}"
                        ))
                    })?
                    .with_timezone(&Utc)
            };
            let facts = calculate_transient_chart_facts(
                &*self.ephemeris,
                natal_input,
                reference_datetime_utc,
                transit_source,
                chart_context,
            )?;
            transit_items.push((
                key.to_string(),
                filter_supported_transit_positions(facts.positions, supported_objects),
            ));
        }
        Ok(transit_items)
    }
}

pub use crate::features::horoscope::contracts::{HoroscopeInstant, HoroscopeInstantPlan};

/// Verified inputs shared by both horoscope views. Only the service can construct it.
pub struct HoroscopeCandidateContext<E> {
    pub(in crate::features::horoscope) ephemeris: Arc<E>,
    pub(in crate::features::horoscope) chart: crate::application::ports::StoredCandidateChart,
    pub(in crate::features::horoscope) profile: crate::domain::CalculationProfileSnapshot,
    pub(in crate::features::horoscope) chart_context: Arc<ChartContextData>,
    pub(in crate::features::horoscope) supported_objects: Vec<HoroscopeSupportedObject>,
    pub(in crate::features::horoscope) theme_mappings: Vec<HoroscopeSignalThemeMapping>,
    pub(in crate::features::horoscope) service_profiles:
        Vec<crate::application::ports::HoroscopeServiceProfile>,
    pub(in crate::features::horoscope) slot_profiles:
        Vec<crate::application::ports::HoroscopeTimeSlotProfile>,
    pub(in crate::features::horoscope) period_profiles:
        Vec<crate::application::ports::HoroscopePeriodProfile>,
    pub(in crate::features::horoscope) scan_profiles:
        Vec<crate::application::ports::HoroscopeScanProfileDefinition>,
    pub(in crate::features::horoscope) local_house_systems:
        std::collections::HashMap<String, crate::domain::HouseSystem>,
}

pub(in crate::features::horoscope) struct LocalDailyGeometry {
    pub input: crate::domain::NatalChartInput,
    pub house_system: crate::domain::HouseSystem,
    pub objects: Vec<crate::domain::ChartObject>,
}

impl<E> HoroscopeCandidateContext<E> {
    pub(in crate::features::horoscope) fn local_daily_geometry(
        &self,
        request: &HoroscopeCalculationRequest,
        bodies: &[crate::domain::ChartObject],
    ) -> Result<Option<LocalDailyGeometry>, RuntimeError> {
        if request.service_code
            != crate::features::horoscope::HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE
        {
            return Ok(None);
        }
        let invalid =
            || RuntimeError::InvalidEngineRequest("HOROSCOPE_LOCAL_CONTEXT_INVALID".into());
        let location = request.location.as_ref().ok_or_else(invalid)?;
        crate::astrology::validation::validate_location(location.latitude, location.longitude)?;
        let code = request.house_system_code.as_ref().ok_or_else(invalid)?;
        let house_system = self
            .local_house_systems
            .get(code)
            .ok_or_else(invalid)?
            .clone();
        if house_system.code != *code {
            return Err(invalid());
        }
        let mut input = self.chart.input.clone();
        input.latitude_deg = location.latitude;
        input.longitude_deg = location.longitude;
        input.altitude_m = None;
        input.house_system_id = house_system.id;
        let mut objects = bodies.to_vec();
        for angle in &self.chart_context.references.angle_points {
            let object = self
                .chart_context
                .chart_objects
                .iter()
                .find(|object| object.id == angle.chart_object_id && object.swe_id.is_none())
                .ok_or_else(invalid)?;
            if objects.iter().any(|existing| existing.id == object.id) {
                return Err(invalid());
            }
            objects.push(object.clone());
        }
        if objects.len() != bodies.len() + 4
            || self.chart_context.references.angle_points.len() != 4
        {
            return Err(invalid());
        }
        Ok(Some(LocalDailyGeometry {
            input,
            house_system,
            objects,
        }))
    }
}

impl<C, H, R, E> HoroscopeService<C, H, R, E>
where
    C: crate::application::chart_context::CandidateChartReader
        + crate::application::ports::CandidateChartStore,
    H: HoroscopeCatalog + crate::application::ports::HoroscopeBuilderCatalog,
    R: ReferenceSystemResolver
        + NatalReferenceStore
        + crate::application::ports::CalculationProfileReader,
    E: EphemerisEngine + Send + Sync + 'static,
{
    pub async fn load_candidate_context(
        &self,
        id: i32,
        selection: &crate::domain::CandidateSelection,
        options: &crate::domain::RuntimeOptions,
        client_scope: &str,
    ) -> Result<HoroscopeCandidateContext<E>, RuntimeError> {
        self.load_candidate_context_with_house(id, selection, options, client_scope, None)
            .await
    }

    pub async fn load_candidate_context_with_house(
        &self,
        id: i32,
        selection: &crate::domain::CandidateSelection,
        options: &crate::domain::RuntimeOptions,
        client_scope: &str,
        house_code: Option<&str>,
    ) -> Result<HoroscopeCandidateContext<E>, RuntimeError> {
        let invalid =
            || RuntimeError::InvalidEngineRequest("invalid linked horoscope chart".into());
        if id <= 0 || client_scope.trim().is_empty() {
            return Err(invalid());
        }
        crate::application::chart_context::validate_selection(selection)?;
        let linked = self.calculations.linked_chart_identity(id).await?;
        if linked.chart_calculation_id != id
            || linked.astrology_profile != selection.astrology_profile
            || linked.reference_version_id != selection.reference_version_id
        {
            return Err(invalid());
        }
        let profile = crate::application::calculation_references::load_calculation_profile(
            &self.references,
            selection.reference_version_id,
            selection.astrology_profile.code(),
        )
        .await?;
        let mut tx = self.calculations.begin().await?;
        let chart = self
            .calculations
            .read_candidate_in_tx(&mut tx, id)
            .await?
            .ok_or_else(invalid)?;
        self.calculations.commit(tx).await?;
        let chart_context = load_chart_context(
            &self.references,
            selection.reference_version_id,
            chart.input.house_system_id,
        )
        .await?;
        crate::application::chart_context::verify_candidate_async(
            &chart,
            &profile,
            &chart_context.chart_objects,
            self.ephemeris.clone(),
            options,
            client_scope,
        )
        .await?;
        let supported_objects = self.horoscope.horoscope_supported_objects().await?;
        let supported_objects =
            order_supported_objects(supported_objects, &chart_context.chart_objects)?;
        let theme_mappings = self.horoscope.horoscope_signal_theme_mappings().await?;
        if theme_mappings.is_empty() {
            return Err(RuntimeError::InvalidRuntimeTable(
                "missing horoscope rules".into(),
            ));
        }
        let service_profiles = self.horoscope.horoscope_service_profiles().await?;
        let slot_profiles = self.horoscope.horoscope_time_slot_profiles().await?;
        let period_profiles = self.horoscope.astral_time_period_profiles().await?;
        let scan_profiles = self.horoscope.horoscope_scan_profiles().await?;
        let local_house_systems = self
            .load_local_house_systems(&service_profiles, house_code)
            .await?;
        Ok(HoroscopeCandidateContext {
            ephemeris: self.ephemeris.clone(),
            chart,
            profile,
            chart_context: Arc::new(chart_context),
            supported_objects,
            theme_mappings,
            service_profiles,
            slot_profiles,
            period_profiles,
            scan_profiles,
            local_house_systems,
        })
    }

    async fn load_local_house_systems(
        &self,
        services: &[crate::application::ports::HoroscopeServiceProfile],
        requested: Option<&str>,
    ) -> Result<std::collections::HashMap<String, crate::domain::HouseSystem>, RuntimeError> {
        let mut systems = std::collections::HashMap::new();
        for code in services
            .iter()
            .filter_map(|s| s.house_system_code.as_deref())
            .chain(requested)
        {
            if systems.contains_key(code) {
                continue;
            }
            let id = self.references.house_system_id_by_code(code).await?;
            let system = self.references.house_system(id).await?;
            systems.insert(code.to_owned(), system);
        }
        Ok(systems)
    }
}

fn order_supported_objects(
    supported: Vec<HoroscopeSupportedObject>,
    objects: &[crate::domain::ChartObject],
) -> Result<Vec<HoroscopeSupportedObject>, RuntimeError> {
    let invalid =
        || RuntimeError::InvalidRuntimeTable("invalid horoscope supported objects".into());
    let mut by_code = std::collections::HashMap::new();
    for object in supported {
        if by_code.insert(object.object_code.clone(), object).is_some() {
            return Err(invalid());
        }
    }
    let mut ordered = Vec::new();
    for object in objects {
        if let Some(supported) = by_code.remove(&object.code) {
            if object.swe_id.is_none() {
                return Err(invalid());
            }
            ordered.push(supported);
        }
    }
    if ordered.is_empty() || !by_code.is_empty() {
        return Err(invalid());
    }
    Ok(ordered)
}
