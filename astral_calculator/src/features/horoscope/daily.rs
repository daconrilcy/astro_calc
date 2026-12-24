//! Calcul horoscope quotidien.

pub(super) mod projection;

use super::HoroscopeCalculationRequest;

use super::application::horoscope_service::HoroscopeCandidateContext;
use super::contracts::{
    HoroscopeAspectView, HoroscopeFactsView, HoroscopeInstant, HoroscopeInstantFacts,
    HoroscopeInstantPlan, HoroscopeTransitPosition,
};
use crate::astrology::ephemeris::EphemerisEngine;
use crate::astrology::transits::calculate_instant_facts;
use crate::shared::error::RuntimeError;
use std::collections::{BTreeMap, HashMap};

impl<E: EphemerisEngine + Send + Sync + 'static> HoroscopeCandidateContext<E> {
    /// Calculate all daily facts before selecting a reading.
    pub async fn calculate_daily_facts(
        &self,
        request: &HoroscopeCalculationRequest,
        offsets: &HashMap<String, i32>,
    ) -> Result<HoroscopeFactsView, RuntimeError> {
        let plan = self
            .daily_plan(request, offsets)
            .map_err(RuntimeError::InvalidEngineRequest)?;
        let local = self.local_daily_geometry(request, &self.configured_objects()?)?;
        if local.is_some() && plan.instants().len() != 12 {
            return Err(RuntimeError::InvalidEngineRequest(
                "HOROSCOPE_LOCAL_SLOT_COUNT_INVALID".into(),
            ));
        }
        self.calculate_plan_with_local(plan, HoroscopeFactsView::request_identity(request)?, local)
            .await
    }

    pub(super) async fn calculate_instant_plan(
        &self,
        plan: HoroscopeInstantPlan,
        request_identity: serde_json::Value,
    ) -> Result<HoroscopeFactsView, RuntimeError> {
        self.calculate_plan_with_local(plan, request_identity, None)
            .await
    }

    async fn calculate_plan_with_local(
        &self,
        plan: HoroscopeInstantPlan,
        request_identity: serde_json::Value,
        local: Option<super::application::horoscope_service::LocalDailyGeometry>,
    ) -> Result<HoroscopeFactsView, RuntimeError> {
        let engine = self.ephemeris.clone();
        let input = self.chart.input.clone();
        let natal = self.chart.facts.clone();
        let profile = self.profile.clone();
        let theme_mappings = self.theme_mappings.clone();
        let objects = self.configured_objects()?;
        let context = self.chart_context.clone();
        tokio::task::spawn_blocking(move || {
            let aspects = &context.aspect_definitions;
            let references = &context.references;
            let mut days = BTreeMap::<_, BTreeMap<_, BTreeMap<_, _>>>::new();
            for instant in plan.instants() {
                let sky = crate::application::transient_chart::calculate_transient_sky_positions(
                    &*engine,
                    &input,
                    instant.utc(),
                    &objects,
                    &context,
                    &profile,
                )?;
                let facts = calculate_instant_facts(
                    instant.utc(),
                    &objects,
                    &sky,
                    &natal.positions,
                    &natal.house_cusps,
                    &profile,
                )?;
                let mut view = HoroscopeInstantFacts::from_transits(instant, facts);
                if let Some(local) = &local {
                    let mut input = local.input.clone();
                    input.birth_datetime_utc = instant.utc();
                    let geometry =
                        crate::application::transient_chart::calculate_local_chart_facts(
                            &*engine,
                            crate::application::transient_chart::LocalChartRequest {
                                input: &input,
                                objects: &local.objects,
                                sky: &sky,
                                aspects,
                                house_system: &local.house_system,
                                references,
                                profile: &profile,
                            },
                        )?;
                    view.local_chart = Some(geometry.chart);
                    view.local_house_placements = geometry.placements;
                    view.angle_activations = geometry.activations;
                }
                days.entry(instant.date())
                    .or_default()
                    .entry(instant.utc())
                    .or_default()
                    .insert(instant.key().to_owned(), view);
            }
            Ok(HoroscopeFactsView {
                astrology_profile: profile.profile.code.clone(),
                profile_id: profile.profile.id,
                reference_version_id: profile.profile.reference_version_id,
                aspect_codes: profile
                    .aspects
                    .iter()
                    .map(|a| (a.aspect_id, a.code.clone()))
                    .collect(),
                request_identity,
                theme_mappings,
                days,
            })
        })
        .await
        .map_err(|error| RuntimeError::Ephemeris(format!("horoscope task failed: {error}")))?
    }

    fn configured_objects(&self) -> Result<Vec<crate::domain::ChartObject>, RuntimeError> {
        self.supported_objects
            .iter()
            .map(|supported| {
                self.chart_context
                    .chart_objects
                    .iter()
                    .find(|object| object.code == supported.object_code && object.swe_id.is_some())
                    .cloned()
                    .ok_or_else(|| {
                        RuntimeError::InvalidRuntimeTable(
                            "missing configured horoscope object".into(),
                        )
                    })
            })
            .collect()
    }
}

impl HoroscopeInstantFacts {
    fn from_transits(
        instant: &HoroscopeInstant,
        facts: crate::astrology::transits::InstantTransitFacts,
    ) -> Self {
        Self {
            key: instant.key().into(),
            date: instant.date(),
            instant_utc: facts.instant_utc,
            positions: facts
                .positions
                .into_iter()
                .map(|fact| HoroscopeTransitPosition {
                    position: fact.position,
                    natal_house_number: fact.natal_house_number,
                })
                .collect(),
            natal_targets: facts
                .natal_targets
                .into_iter()
                .map(|fact| HoroscopeTransitPosition {
                    position: fact.position,
                    natal_house_number: fact.natal_house_number,
                })
                .collect(),
            sky_aspects: facts
                .sky_aspects
                .into_iter()
                .map(HoroscopeAspectView::from)
                .collect(),
            natal_transits: facts
                .natal_transits
                .into_iter()
                .map(HoroscopeAspectView::from)
                .collect(),
            local_chart: None,
            local_house_placements: Vec::new(),
            angle_activations: Vec::new(),
        }
    }
}
