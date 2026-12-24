//! Projection commune des faits horaires vers les lectures.
use super::super::contracts::{
    HoroscopeFactsView, HoroscopeInstant, HoroscopeInstantFacts, HoroscopeInstantPlan,
    HoroscopeTransitFact, HoroscopeTransitPosition,
};
use super::super::{
    HoroscopeCalculationRequest, HoroscopeCalculationResponse, HoroscopeCalculationSlot,
};
use crate::shared::error::RuntimeError;
use std::collections::HashMap;

pub(in crate::features::horoscope) struct ProjectedInstant {
    pub(in crate::features::horoscope) sky: serde_json::Value,
    pub(in crate::features::horoscope) moon: serde_json::Value,
    pub(in crate::features::horoscope) transits: Vec<HoroscopeTransitFact>,
    pub(in crate::features::horoscope) sky_aspects: Vec<serde_json::Value>,
    pub(in crate::features::horoscope) houses: Vec<serde_json::Value>,
}

impl HoroscopeFactsView {
    pub(in crate::features::horoscope) fn request_identity(
        request: &impl serde::Serialize,
    ) -> Result<serde_json::Value, RuntimeError> {
        let mut value = serde_json::to_value(request)?;
        for (path, key) in [
            ("/slots", "slot_code"),
            ("/scan_plan/snapshots", "snapshot_key"),
        ] {
            if let Some(items) = value.pointer_mut(path).and_then(|v| v.as_array_mut()) {
                items.sort_by(|a, b| a[key].as_str().cmp(&b[key].as_str()));
            }
        }
        if let Some(dates) = value
            .pointer_mut("/period_resolution/included_dates")
            .and_then(|v| v.as_array_mut())
        {
            dates.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
        }
        Ok(value)
    }

    /// Select a daily reading only after the complete facts have been calculated.
    pub fn project_daily(
        &self,
        request: &HoroscopeCalculationRequest,
        offsets: &HashMap<String, i32>,
    ) -> Result<HoroscopeCalculationResponse, RuntimeError> {
        self.check_request(request)?;
        let plan = HoroscopeInstantPlan::daily(request, offsets)
            .map_err(RuntimeError::InvalidEngineRequest)?;
        let mut slots = Vec::new();
        for instant in plan.instants() {
            let facts = self.require_instant(instant)?;
            let slot = request
                .slots
                .iter()
                .find(|slot| slot.slot_code == instant.key())
                .ok_or_else(|| invalid_view("missing slot"))?;
            if request.service_code
                == super::super::HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE
                && facts.local_chart.is_none()
            {
                return Err(invalid_view("premium local geometry missing"));
            }
            let projected = self.project_instant(facts)?;
            slots.push(HoroscopeCalculationSlot {
                slot_code: slot.slot_code.clone(),
                reference_local_time: slot.reference_local_time.clone(),
                reference_datetime_utc: Some(instant.utc().to_rfc3339()),
                sky_snapshot: projected.sky,
                moon_context: projected.moon,
                transits_to_natal: projected.transits,
                current_sky_aspects: projected.sky_aspects,
                natal_house_activations: projected.houses,
                local_chart: facts.local_chart.clone(),
                local_house_placements: facts.local_house_placements.clone(),
                angle_activations: facts.angle_activations.clone(),
                calculation_warnings: Vec::new(),
            });
        }
        let evidence_keys = slots
            .iter()
            .flat_map(|slot| &slot.transits_to_natal)
            .map(|fact| fact.evidence_key.clone())
            .collect();
        Ok(HoroscopeCalculationResponse {
            contract_version: "horoscope_calculation_response".into(),
            service_code: request.service_code.clone(),
            period: request.period.clone(),
            slots,
            calculation_warnings: Vec::new(),
            evidence_keys,
        })
    }

    pub(in crate::features::horoscope) fn require_instant(
        &self,
        instant: &HoroscopeInstant,
    ) -> Result<&HoroscopeInstantFacts, RuntimeError> {
        self.instant(instant)
            .ok_or_else(|| invalid_view("missing instant"))
    }

    pub(in crate::features::horoscope) fn check_request(
        &self,
        request: &impl serde::Serialize,
    ) -> Result<(), RuntimeError> {
        if self.request_identity != Self::request_identity(request)? {
            return Err(RuntimeError::InvalidEngineRequest(
                "HOROSCOPE_FACT_REQUEST_MISMATCH".into(),
            ));
        }
        Ok(())
    }
}

impl HoroscopeFactsView {
    pub(in crate::features::horoscope) fn project_instant(
        &self,
        facts: &HoroscopeInstantFacts,
    ) -> Result<ProjectedInstant, RuntimeError> {
        let moon = facts
            .positions
            .iter()
            .find(|p| p.position.object_code == "moon");
        let sky = serde_json::json!({
            "reference_datetime_utc": facts.instant_utc,
            "visible_objects": facts.positions.iter().map(|p| &p.position.object_code).collect::<Vec<_>>(),
            "source": "profiled_transit"
        });
        let moon = serde_json::json!({
            "moon_sign": moon.map(|p| &p.position.sign_code),
            "natal_house": moon.map(|p| p.natal_house_number),
            "theme_code": moon.map(|p| self.moon_theme(p.natal_house_number)).transpose()?.flatten(),
            "source": "profiled_transit"
        });
        let mut transits = Vec::new();
        for aspect in &facts.natal_transits {
            let source = find_position(&facts.positions, aspect.source_id)?;
            let target = find_position(&facts.natal_targets, aspect.target_id)?;
            let code = self
                .aspect_codes
                .get(&aspect.aspect_id)
                .ok_or_else(|| invalid_view("missing aspect"))?;
            transits.push(HoroscopeTransitFact {
                evidence_key: format!(
                    "{}:{}:{}:{}",
                    facts.instant_utc, aspect.source_id, aspect.aspect_id, aspect.target_id
                ),
                fact_type: "transit_to_natal".into(),
                source: "profiled_transit".into(),
                transiting_object: source.position.object_code.clone(),
                natal_target: Some(format!("natal_{}", target.position.object_code)),
                aspect: Some(code.clone()),
                orb_deg: Some(aspect.orb_deg),
                natal_house: Some(target.natal_house_number),
            });
        }
        transits.sort_by(|a, b| {
            a.orb_deg
                .unwrap_or(f64::INFINITY)
                .total_cmp(&b.orb_deg.unwrap_or(f64::INFINITY))
                .then_with(|| a.evidence_key.cmp(&b.evidence_key))
        });
        let mut sky_aspects = Vec::new();
        for aspect in &facts.sky_aspects {
            let source = find_position(&facts.positions, aspect.source_id)?;
            let target = find_position(&facts.positions, aspect.target_id)?;
            let code = self
                .aspect_codes
                .get(&aspect.aspect_id)
                .ok_or_else(|| invalid_view("missing aspect"))?;
            sky_aspects.push(serde_json::json!({
                "source": source.position.object_code, "target": target.position.object_code,
                "aspect": code, "orb_deg": aspect.orb_deg
            }));
        }
        let houses = facts
            .positions
            .iter()
            .map(|p| {
                serde_json::json!({
                    "object": p.position.object_code, "house": p.natal_house_number
                })
            })
            .collect();
        Ok(ProjectedInstant {
            sky,
            moon,
            transits,
            sky_aspects,
            houses,
        })
    }

    fn moon_theme(&self, house: i32) -> Result<Option<&str>, RuntimeError> {
        let target = format!("natal_house_{house}");
        let matches: Vec<_> = self
            .theme_mappings
            .iter()
            .filter(|mapping| {
                mapping.match_object == "moon"
                    && mapping.match_aspect.is_none()
                    && mapping
                        .match_natal_target
                        .as_deref()
                        .is_none_or(|t| t == target)
            })
            .collect();
        let exact = matches
            .iter()
            .any(|mapping| mapping.match_natal_target.is_some());
        let mut themes = matches
            .iter()
            .filter(|mapping| mapping.match_natal_target.is_some() == exact)
            .map(|mapping| mapping.theme_code.as_str());
        let first = themes.next();
        if themes.any(|theme| Some(theme) != first) {
            return Err(invalid_view("ambiguous moon theme"));
        }
        Ok(first)
    }
}

pub(in crate::features::horoscope) fn invalid_view(reason: &str) -> RuntimeError {
    RuntimeError::InvalidRuntimeTable(format!("invalid horoscope facts view: {reason}"))
}

fn find_position(
    positions: &[HoroscopeTransitPosition],
    id: i32,
) -> Result<&HoroscopeTransitPosition, RuntimeError> {
    positions
        .iter()
        .find(|p| p.position.chart_object_id == id)
        .ok_or_else(|| invalid_view("missing position"))
}
