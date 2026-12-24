use super::*;
pub fn validate_public_request_for_service(
    service_code: &str,
    payload: &Value,
) -> Result<HoroscopePublicRequest, GenerationError> {
    validate_public_schema(service_code, payload)?;
    validate_supported_service_code(service_code)?;
    let request = validate_public_request(payload)?;
    validate_selection(
        service_code,
        request.request_contract_version.as_deref(),
        request.astrology_profile.as_deref(),
        request.reference_version_id,
    )?;
    let premium = service_code == HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE;
    if premium
        != request
            .house_system
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
        || premium != request.location.is_some()
        || (!premium
            && (payload.get("house_system").is_some()
                || payload.get("location").is_some()
                || payload.get("detail_level").is_some()))
        || request
            .detail_level
            .as_deref()
            .is_some_and(|s| s != "premium_rich")
        || !matches!(
            request.audience_level.as_str(),
            "general" | "beginner" | "intermediate" | "expert"
        )
        || !(2..=8).contains(&request.target_language.len())
        || payload.get("offsets").is_some_and(Value::is_null)
    {
        return Err(horoscope_error("HOROSCOPE_PAYLOAD_INVALID"));
    }
    Ok(request)
}
pub fn validate_public_request(payload: &Value) -> Result<HoroscopePublicRequest, GenerationError> {
    let request: HoroscopePublicRequest =
        serde_json::from_value(payload.clone()).map_err(|err| {
            GenerationError::with_details(
                GenerationErrorCode::InvalidInput,
                format!("HOROSCOPE_PAYLOAD_INVALID: {err}"),
                Value::Null,
            )
        })?;
    if request.chart_calculation_id.trim().is_empty() {
        return Err(horoscope_error("HOROSCOPE_NATAL_CHART_REQUIRED"));
    }
    NaiveDate::parse_from_str(&request.date, "%Y-%m-%d").map_err(|_| {
        GenerationError::with_details(
            GenerationErrorCode::InvalidInput,
            "HOROSCOPE_PAYLOAD_INVALID: date must be YYYY-MM-DD",
            Value::Null,
        )
    })?;
    if request.timezone.parse::<Tz>().is_err() {
        return Err(GenerationError::with_details(
            GenerationErrorCode::InvalidInput,
            "HOROSCOPE_PAYLOAD_INVALID: timezone must be an IANA timezone",
            Value::Null,
        ));
    }
    Ok(request)
}
