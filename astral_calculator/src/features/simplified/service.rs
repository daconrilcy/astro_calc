use super::request::AstroSimplifiedNatalRequest;
use crate::shared::error::RuntimeError;

impl AstroSimplifiedNatalRequest {
    /// Présente uniquement les signes stables comme faits interprétables.
    pub fn present_window_signs(
        summary: &crate::astrology::uncertainty::WindowSummary,
        profile: &crate::domain::CalculationProfileSnapshot,
        objects: &[crate::domain::ChartObject],
        cusp_warning_orb_deg: f64,
    ) -> Result<serde_json::Value, RuntimeError> {
        let collected = super::facts::collect_summary_sign_facts(
            summary,
            profile,
            objects,
            cusp_warning_orb_deg,
        )?;
        Ok(serde_json::json!({
            "facts": collected.facts,
            "ambiguous_facts": collected.ambiguous_facts,
            "cusp_warnings": collected.cusp_warnings,
        }))
    }
}
