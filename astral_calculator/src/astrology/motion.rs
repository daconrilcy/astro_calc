//! Résolution métier des états de mouvement apparent.

use crate::domain::MotionStateReference;

/// Retourne l'état de mouvement correspondant à la vitesse apparente.
pub fn motion_state_for_speed(
    speed_deg_per_day: Option<f64>,
    motion_states: &[MotionStateReference],
) -> Option<&MotionStateReference> {
    motion_state_for_speed_with_threshold(speed_deg_per_day, 0.0001, motion_states)
}

/// Classe la vitesse mesurée selon le seuil de station du profil.
pub fn motion_state_for_speed_with_threshold(
    speed_deg_per_day: Option<f64>,
    station_deg_per_day: f64,
    motion_states: &[MotionStateReference],
) -> Option<&MotionStateReference> {
    let speed = speed_deg_per_day?;
    if !speed.is_finite() || !station_deg_per_day.is_finite() || station_deg_per_day <= 0.0 {
        return None;
    }
    let code = if speed.abs() <= station_deg_per_day {
        "stationary"
    } else if speed < 0.0 {
        "retrograde"
    } else {
        "direct"
    };
    motion_states.iter().find(|state| state.code == code)
}

pub(crate) fn apply_profile_motion(
    positions: &mut [crate::domain::ObjectPositionFact],
    references: &crate::domain::CalculationReferenceData,
    profile: &crate::domain::CalculationProfileSnapshot,
) -> Result<(), crate::shared::error::RuntimeError> {
    for position in positions {
        let Some(speed) = position.apparent_speed_deg_per_day else {
            continue;
        };
        let state = crate::astrology::motion::motion_state_for_speed_with_threshold(
            Some(speed),
            profile.profile.station_deg_per_day,
            &references.motion_states,
        )
        .ok_or_else(|| {
            crate::shared::error::RuntimeError::InvalidRuntimeTable(
                "missing profile motion state".into(),
            )
        })?;
        position.motion_state_id = Some(state.id);
        let mut context = position
            .context()
            .unwrap_or(crate::domain::PositionFactContext {
                sign_context: None,
                house_context: None,
                house_modality: None,
                object_context: None,
                motion_context: None,
                angle_context: None,
                visibility_context: None,
            });
        context.motion_context = Some(crate::domain::MotionContext {
            motion_state: Some(state.code.clone()),
            label: Some(state.label.clone()),
            motion_family: Some(state.motion_family.clone()),
        });
        position.facts_json = Some(context.to_facts_json());
    }
    Ok(())
}
