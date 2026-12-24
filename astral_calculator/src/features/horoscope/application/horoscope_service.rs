//! Module astral_calculator\src\features\horoscope\application\horoscope_service.rs du moteur astral_calculator.

use std::sync::Arc;

use crate::application::chart_context::{invalid_input, load_chart_context, ChartContextData};

use crate::application::ports::{HoroscopeCatalog, NatalReferenceStore, ReferenceSystemResolver};

use crate::astrology::ephemeris::EphemerisEngine;

use crate::features::horoscope::{
    HoroscopeCalculationRequest, HoroscopeSignalThemeMapping, HoroscopeSupportedObject,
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

impl<C, H, R, E> HoroscopeService<C, H, R, E> {
    /// Fonction new.
    pub fn new(calculations: C, horoscope: H, references: R, ephemeris: Arc<E>) -> Self {
        Self {
            calculations,
            horoscope,
            references,
            ephemeris,
        }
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
        let linked =
            self.calculations
                .linked_chart_identity(id)
                .await
                .map_err(|error| match error {
                    RuntimeError::InvalidEngineRequest(message)
                        if message == "completed compatible candidate chart not found" =>
                    {
                        invalid_input("compatible linked chart not found")
                    }
                    other => other,
                })?;
        if linked.chart_calculation_id != id
            || linked.astrology_profile != selection.astrology_profile
            || linked.reference_version_id != selection.reference_version_id
        {
            return Err(invalid_input("linked chart profile or revision mismatch"));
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
            .ok_or_else(|| invalid_input("compatible linked chart not found"))?;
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
