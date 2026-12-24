use crate::application::ports::{
    CalculationReferenceLoader, ReferenceSystemLookup, ReferenceVersionProvider,
};
use crate::domain::CalculationReferenceData;
use crate::shared::error::RuntimeError;

pub async fn load_calculation_profile<
    R: crate::application::ports::CalculationProfileReader + ?Sized,
>(
    repository: &R,
    version_id: i32,
    code: &str,
) -> Result<crate::domain::CalculationProfileSnapshot, RuntimeError> {
    let snapshot = repository.calculation_profile(version_id, code).await?;
    crate::astrology::profile::validate_profile(&snapshot)?;
    if snapshot.profile.reference_version_id != version_id || snapshot.profile.code != code {
        return Err(RuntimeError::InvalidRuntimeTable(
            "calculation profile identity mismatch".into(),
        ));
    }
    Ok(snapshot)
}

pub async fn load_calculation_reference_data<R>(
    repository: &R,
) -> Result<CalculationReferenceData, RuntimeError>
where
    R: CalculationReferenceLoader + ReferenceSystemLookup + ?Sized,
{
    Ok(CalculationReferenceData {
        tropical_zodiacal_reference_system_id: repository
            .zodiacal_reference_system_id_by_key("tropical")
            .await?,
        geocentric_coordinate_reference_system_id: repository
            .coordinate_reference_system_id_by_key("geocentric")
            .await?,
        signs: repository.sign_references().await?,
        houses: repository.house_references().await?,
        motion_states: repository.motion_state_references().await?,
        horizon_positions: repository.horizon_position_references().await?,
        angle_points: repository.angle_point_references().await?,
    })
}

pub async fn load_default_calculation_reference_data<R>(
    repository: &R,
) -> Result<(i32, CalculationReferenceData), RuntimeError>
where
    R: CalculationReferenceLoader + ReferenceSystemLookup + ReferenceVersionProvider + ?Sized,
{
    Ok((
        repository.default_reference_version_id().await?,
        load_calculation_reference_data(repository).await?,
    ))
}
