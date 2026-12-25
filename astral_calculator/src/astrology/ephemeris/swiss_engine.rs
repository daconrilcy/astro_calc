use super::*;

impl EphemerisEngine for SwissEphemerisEngine {
    fn parallel_window_observations(&self) -> bool {
        true
    }

    #[cfg(feature = "swisseph-engine")]
    fn geocentric_samples(
        &self,
        instant: chrono::DateTime<chrono::Utc>,
        bodies: &[i32],
    ) -> Result<GeocentricSamples, RuntimeError> {
        SwissEphemerisEngine::geocentric_samples(self, instant, bodies)
    }

    fn check_sources(
        &self,
        input: &NatalChartInput,
        objects: &[ChartObject],
    ) -> Result<(), RuntimeError> {
        #[cfg(feature = "swisseph-engine")]
        {
            let bodies: Vec<_> = objects.iter().filter_map(|o| o.swe_id).collect();
            self.geocentric_samples(input.birth_datetime_utc, &bodies)
                .map(|_| ())
        }
        #[cfg(not(feature = "swisseph-engine"))]
        {
            let _ = (input, objects);
            Err(RuntimeError::EphemerisUnavailable(
                "swisseph-engine feature disabled".into(),
            ))
        }
    }

    #[cfg(feature = "swisseph-engine")]
    /// Calcule le thème en interrogeant Swiss Ephemeris puis enrichit les faits
    /// avec les références métier chargées depuis la base.
    fn calculate_chart(
        &self,
        input: &NatalChartInput,
        chart_objects: &[ChartObject],
        aspects: &[AspectDefinition],
        house_system: &HouseSystem,
        references: &CalculationReferenceData,
    ) -> Result<CalculatedChartFacts, RuntimeError> {
        use crate::astrology::aspects::detect_aspects;
        use crate::astrology::house_geometry::house_number_from_cusps;
        use crate::astrology::motion::motion_state_for_speed;
        use crate::astrology::zodiac::sign_for_longitude;
        use swiss_eph::safe::GeoPos;

        validate_supported_reference_systems(input, references)?;
        let bodies: Vec<_> = chart_objects
            .iter()
            .filter_map(|object| object.swe_id)
            .collect();
        let samples = self.geocentric_samples(input.birth_datetime_utc, &bodies)?;
        crate::astrology::swisseph_runtime::with_session(
            &self.ephemeris_path,
            input.longitude_deg,
            input.latitude_deg,
            input.altitude_m.unwrap_or(0.0),
            |session| {
                let (_, jd_ut) = session.time(input.birth_datetime_utc)?;
                let geopos = GeoPos {
                    longitude: input.longitude_deg,
                    latitude: input.latitude_deg,
                    altitude: input.altitude_m.unwrap_or(0.0),
                };
                let house_code = house_system_code(&house_system.calculation_engine_code)?;
                let (cusps_raw, ascendant, mc) =
                    session.houses(jd_ut, input.latitude_deg, input.longitude_deg, house_code)?;

                let mut house_cusps = Vec::with_capacity(12);
                for house_number in 1..=12 {
                    let longitude = crate::astrology::angles::normalize_degrees(
                        cusps_raw[(house_number - 1) as usize],
                    );
                    let house = house_reference_for_number(&references.houses, house_number)?;
                    let sign = sign_for_longitude(&references.signs, longitude)?;
                    house_cusps.push(HouseCuspFact {
                        house_id: house.id,
                        house_number,
                        sign_id: sign.id,
                        longitude_deg: longitude,
                    });
                }

                let mut positions = Vec::new();

                add_angle_positions(
                    input,
                    chart_objects,
                    references,
                    &house_cusps,
                    &mut positions,
                    ascendant,
                    mc,
                )?;

                for object in chart_objects
                    .iter()
                    .filter(|object| object.swe_id.is_some())
                {
                    let body = object.swe_id.unwrap();
                    let position = samples
                        .positions
                        .iter()
                        .find(|sample| sample.body == body)
                        .ok_or_else(|| RuntimeError::Ephemeris("missing shared position".into()))?;
                    let longitude = position.longitude;
                    let latitude = position.latitude;
                    let speed = position.longitude_speed;
                    let house_number = house_number_from_cusps(longitude, &house_cusps)
                        .ok_or_else(|| {
                            RuntimeError::Ephemeris("invalid body house partition".into())
                        })?;
                    let sign = sign_for_longitude(&references.signs, longitude)?;
                    let house = house_reference_for_number(&references.houses, house_number)?;
                    let motion_state =
                        motion_state_for_speed(Some(speed), &references.motion_states);
                    let motion_state_id = motion_state.map(|state| state.id);
                    let equatorial = session.position(
                        jd_ut,
                        body,
                        swiss_eph::SEFLG_EQUATORIAL | swiss_eph::SEFLG_TOPOCTR,
                    )?;
                    let altitude_deg = session.altitude(
                        jd_ut,
                        [geopos.longitude, geopos.latitude, geopos.altitude],
                        [
                            equatorial.values[0],
                            equatorial.values[1],
                            equatorial.values[2],
                        ],
                    )?;
                    let horizon_position_code = horizon_position_code_for_altitude(altitude_deg);
                    let horizon_position_id =
                        horizon_position_id(references, horizon_position_code)?;

                    positions.push(ObjectPositionFact {
                        chart_object_id: object.id,
                        object_code: object.code.clone(),
                        object_name: object.name.clone(),
                        zodiacal_reference_system_id: input.zodiacal_reference_system_id,
                        coordinate_reference_system_id: input.coordinate_reference_system_id,
                        sign_id: sign.id,
                        sign_code: sign.code.clone(),
                        sign_name: sign.name.clone(),
                        house_id: Some(house.id),
                        house_number: Some(house_number),
                        house_name: Some(house.name.clone()),
                        motion_state_id,
                        horizon_position_id: Some(horizon_position_id),
                        longitude_deg: longitude,
                        latitude_deg: Some(latitude),
                        apparent_speed_deg_per_day: Some(speed),
                        altitude_deg: Some(altitude_deg),
                        is_visible: Some(matches!(
                            horizon_position_code,
                            "above_horizon" | "on_horizon"
                        )),
                        facts_json: PositionFactContext::facts_json_for_calculated_position(
                            sign,
                            Some(house),
                            object,
                            motion_state,
                            horizon_position_id,
                            horizon_position_code,
                            altitude_deg,
                        ),
                    });
                }

                let aspects = detect_aspects(&positions, aspects);

                Ok(CalculatedChartFacts {
                    positions,
                    house_cusps,
                    aspects,
                })
            },
        )
    }

    #[cfg(not(feature = "swisseph-engine"))]
    /// Signale explicitement qu'aucun calcul réel n'est disponible sans la
    /// feature `swisseph-engine`.
    fn calculate_chart(
        &self,
        _input: &NatalChartInput,
        _chart_objects: &[ChartObject],
        _aspects: &[AspectDefinition],
        _house_system: &HouseSystem,
        _references: &CalculationReferenceData,
    ) -> Result<CalculatedChartFacts, RuntimeError> {
        Err(RuntimeError::Ephemeris(
            format!(
                "Swiss Ephemeris support is disabled for path {}; rebuild with --features swisseph-engine",
                self.ephemeris_path.display()
            ),
        ))
    }
}
