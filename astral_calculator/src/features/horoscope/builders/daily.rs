use super::*;

/// Fonction build_horoscope_daily_calculation_request_from_public.
pub async fn build_horoscope_daily_calculation_request_from_public<R>(
    repository: &R,
    service_code: &str,
    payload: &Value,
) -> Result<HoroscopeCalculationRequest, String>
where
    R: HoroscopeBuilderCatalog,
{
    validate_daily_service_code(service_code)?;
    let request: DailyPublicRequest =
        serde_json::from_value(payload.clone()).map_err(|err| err.to_string())?;
    validate_daily_public_request(service_code, &request)?;
    let profile = service_profile(repository, service_code).await?;
    let premium = service_code == HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE;
    let slot_profile_code = if premium {
        profile.time_slot_profile_code.clone()
    } else {
        None
    };
    validate_slot_profile(
        profile.time_slot_profile_code.as_deref(),
        slot_profile_code.as_deref(),
        premium,
    )?;
    let mut slots = slot_profiles(repository, service_code).await?;
    slots.sort_by_key(|slot| slot.sort_order);
    Ok(HoroscopeCalculationRequest {
        contract_version: "horoscope_calculation_request".into(),
        service_code: service_code.to_string(),
        chart_calculation_id: request.chart_calculation_id,
        period: HoroscopePeriod {
            date: request.date,
            timezone: request.timezone,
        },
        location: if service_code == HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE {
            request.location
        } else {
            None
        },
        slot_profile_code,
        house_system_code: if service_code == HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE {
            profile.house_system_code
        } else {
            None
        },
        calculation_features: if service_code == HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE
        {
            vec![
                "sky_snapshot".into(),
                "moon_context".into(),
                "natal_transits".into(),
                "natal_house_activations".into(),
                "local_chart".into(),
                "local_angles".into(),
                "local_houses".into(),
                "local_house_placements".into(),
            ]
        } else {
            Vec::new()
        },
        slots: slots
            .into_iter()
            .map(|slot| HoroscopeCalculationSlotRequest {
                slot_code: slot.slot_code,
                start_local_time: slot.start_local_time,
                end_local_time: slot.end_local_time,
                reference_local_time: slot.reference_local_time,
            })
            .collect(),
    })
}

/// Fonction validate_daily_service_code.
fn validate_daily_service_code(service_code: &str) -> Result<(), String> {
    if matches!(
        service_code,
        HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE
            | HOROSCOPE_FREE_DAILY_SERVICE_CODE
            | HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE
    ) {
        Ok(())
    } else {
        Err("HOROSCOPE_SERVICE_NOT_IMPLEMENTED".to_string())
    }
}

/// Fonction validate_daily_public_request.
fn validate_daily_public_request(
    service_code: &str,
    request: &DailyPublicRequest,
) -> Result<(), String> {
    let date = NaiveDate::parse_from_str(&request.date, "%Y-%m-%d")
        .map_err(|_| "HOROSCOPE_PAYLOAD_INVALID: date must be YYYY-MM-DD".to_string())?;
    let tz = request
        .timezone
        .parse::<Tz>()
        .map_err(|_| "HOROSCOPE_PAYLOAD_INVALID: timezone must be an IANA timezone".to_string())?;
    crate::shared::time::civil_day_bounds(tz, date)
        .ok_or_else(|| "HOROSCOPE_PAYLOAD_INVALID: nonexistent civil date".to_string())?;
    if request.chart_calculation_id.trim().is_empty() {
        return Err("HOROSCOPE_NATAL_CHART_REQUIRED".to_string());
    }
    if service_code == HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE {
        let location = request
            .location
            .as_ref()
            .ok_or_else(|| "HOROSCOPE_LOCATION_REQUIRED".to_string())?;
        if !(-90.0..=90.0).contains(&location.latitude)
            || !(-180.0..=180.0).contains(&location.longitude)
        {
            return Err(
                "HOROSCOPE_PAYLOAD_INVALID: location latitude/longitude out of range".to_string(),
            );
        }
    }
    Ok(())
}

/// Fonction slot_profiles.
async fn slot_profiles<R>(repository: &R, service_code: &str) -> Result<Vec<SlotProfileRow>, String>
where
    R: HoroscopeBuilderCatalog,
{
    let mut slots = repository
        .horoscope_time_slot_profiles()
        .await
        .map_err(|err| err.to_string())?
        .into_iter()
        .filter(|row| row.service_code == service_code)
        .map(|row| SlotProfileRow {
            slot_code: row.slot_code,
            start_local_time: row.start_local_time,
            end_local_time: row.end_local_time,
            reference_local_time: row.reference_local_time,
            sort_order: row.sort_order,
        })
        .collect::<Vec<SlotProfileRow>>();
    slots.sort_by_key(|slot| slot.sort_order);
    Ok(slots)
}
