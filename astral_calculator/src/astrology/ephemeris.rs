//! Adaptateurs de calcul éphémérides et assemblage des faits astrologiques
//! bruts.

use std::path::{Path, PathBuf};

use crate::astrology::profile::ProfileContext;
#[cfg(feature = "swisseph-engine")]
use crate::domain::HouseCuspFact;
#[cfg(feature = "swisseph-engine")]
use crate::domain::{AnglePointReference, HouseReference, PositionFactContext};
use crate::domain::{
    AspectDefinition, CalculatedChartFacts, CalculationProfileSnapshot, CalculationReferenceData,
    ChartObject, HouseSystem, NatalChartInput, ObjectPositionFact,
};
use crate::shared::error::RuntimeError;

/// Abstraction du moteur capable de produire un thème natal calculé.
pub trait EphemerisEngine {
    /// Calcule les faits avec un profil explicite, avec ou sans géométrie locale.
    fn calculate_profile_chart(
        &self,
        input: &NatalChartInput,
        chart_objects: &[ChartObject],
        aspects: &[AspectDefinition],
        house_system: Option<&HouseSystem>,
        references: &CalculationReferenceData,
        profile: &CalculationProfileSnapshot,
        context: ProfileContext,
    ) -> Result<CalculatedChartFacts, RuntimeError> {
        validate_supported_reference_systems(input, references)?;
        if input.reference_version_id != profile.profile.reference_version_id
            || context == ProfileContext::TransitToNatal
        {
            return Err(RuntimeError::InvalidRuntimeTable(
                "inconsistent chart calculation profile".into(),
            ));
        }
        let mut chart = match house_system {
            Some(system) => self.calculate_chart(input, chart_objects, &[], system, references)?,
            None => CalculatedChartFacts {
                positions: self.profile_geocentric_positions(input, chart_objects, references)?,
                house_cusps: Vec::new(),
                aspects: Vec::new(),
            },
        };
        crate::astrology::motion::apply_profile_motion(&mut chart.positions, references, profile)?;
        chart.aspects = crate::astrology::aspects::profile_aspect_facts(
            &chart.positions,
            aspects,
            profile,
            context,
        )?;
        if !chart
            .positions
            .iter_mut()
            .all(|position| position.bind_calculation_profile(profile))
        {
            return Err(RuntimeError::InvalidRuntimeTable(
                "invalid position facts".into(),
            ));
        }
        Ok(chart)
    }

    /// Construit les positions géocentriques sans inventer de maisons ou d'angles.
    fn profile_geocentric_positions(
        &self,
        input: &NatalChartInput,
        chart_objects: &[ChartObject],
        references: &CalculationReferenceData,
    ) -> Result<Vec<ObjectPositionFact>, RuntimeError> {
        let bodies: Vec<_> = chart_objects
            .iter()
            .filter_map(|object| object.swe_id)
            .collect();
        let samples = self.geocentric_samples(input.birth_datetime_utc, &bodies)?;
        chart_objects
            .iter()
            .filter(|object| object.swe_id.is_some())
            .map(|object| {
                let sample = samples
                    .positions
                    .iter()
                    .find(|sample| Some(sample.body) == object.swe_id)
                    .ok_or_else(|| RuntimeError::Ephemeris("missing shared position".into()))?;
                let sign = crate::astrology::zodiac::sign_for_longitude(
                    &references.signs,
                    sample.longitude,
                )?;
                Ok(ObjectPositionFact {
                    chart_object_id: object.id,
                    object_code: object.code.clone(),
                    object_name: object.name.clone(),
                    zodiacal_reference_system_id: input.zodiacal_reference_system_id,
                    coordinate_reference_system_id: input.coordinate_reference_system_id,
                    sign_id: sign.id,
                    sign_code: sign.code.clone(),
                    sign_name: sign.name.clone(),
                    house_id: None,
                    house_number: None,
                    house_name: None,
                    motion_state_id: None,
                    horizon_position_id: None,
                    longitude_deg: sample.longitude,
                    latitude_deg: Some(sample.latitude),
                    apparent_speed_deg_per_day: Some(sample.longitude_speed),
                    altitude_deg: None,
                    is_visible: None,
                    facts_json: None,
                })
            })
            .collect()
    }
    /// Vérifie les sources pour cet instant avant toute réutilisation de faits.
    fn check_sources(
        &self,
        _input: &NatalChartInput,
        _objects: &[ChartObject],
    ) -> Result<(), RuntimeError> {
        Ok(())
    }

    /// Calcule des positions géocentriques sans géométrie locale.
    fn geocentric_samples(
        &self,
        _instant: chrono::DateTime<chrono::Utc>,
        _bodies: &[i32],
    ) -> Result<GeocentricSamples, RuntimeError> {
        Err(RuntimeError::EphemerisUnavailable(
            "geocentric positions unavailable".into(),
        ))
    }

    /// Calcule l'ensemble des positions, cuspides et aspects d'un thème.
    fn calculate_chart(
        &self,
        input: &NatalChartInput,
        chart_objects: &[ChartObject],
        aspects: &[AspectDefinition],
        house_system: &HouseSystem,
        references: &CalculationReferenceData,
    ) -> Result<CalculatedChartFacts, RuntimeError>;

    /// Alias explicite pour les appels métier orientés thème natal.
    fn calculate_natal(
        &self,
        input: &NatalChartInput,
        chart_objects: &[ChartObject],
        aspects: &[AspectDefinition],
        house_system: &HouseSystem,
        references: &CalculationReferenceData,
    ) -> Result<CalculatedChartFacts, RuntimeError> {
        self.calculate_chart(input, chart_objects, aspects, house_system, references)
    }
}

#[derive(Debug, Clone)]
/// Implémentation basée sur Swiss Ephemeris et un répertoire local
/// d'éphémérides.
pub struct SwissEphemerisEngine {
    ephemeris_path: PathBuf,
}

impl SwissEphemerisEngine {
    /// Construit un moteur pointant vers un dossier d'éphémérides.
    pub fn new(ephemeris_path: impl Into<PathBuf>) -> Self {
        Self {
            ephemeris_path: ephemeris_path.into(),
        }
    }

    /// Utilise l'emplacement standard du workspace pour les fichiers `.se1`.
    pub fn default_from_workspace() -> Self {
        Self::new(Path::new("..").join("ephe").join("se-2026a"))
    }

    /// Expose le chemin effectif utilisé par le moteur.
    pub fn ephemeris_path(&self) -> &Path {
        &self.ephemeris_path
    }
}

pub use crate::astrology::swisseph_runtime::{
    GeocentricSample, GeocentricSamples, SourceCapability,
};

impl SwissEphemerisEngine {
    /// Verify native house geometry without accepting a fallback.
    pub fn check_house_geometry(
        &self,
        instant: chrono::DateTime<chrono::Utc>,
        latitude: f64,
        longitude: f64,
        system: &str,
    ) -> Result<(), RuntimeError> {
        #[cfg(feature = "swisseph-engine")]
        {
            let code = house_system_code(system)?;
            crate::astrology::swisseph_runtime::probe_house_geometry(
                &self.ephemeris_path,
                instant,
                latitude,
                longitude,
                code,
            )
        }
        #[cfg(not(feature = "swisseph-engine"))]
        {
            let _ = (instant, latitude, longitude, system);
            Err(RuntimeError::EphemerisUnavailable("Swiss disabled".into()))
        }
    }
}

impl EphemerisEngine for SwissEphemerisEngine {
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

#[cfg(feature = "swisseph-engine")]
/// Injecte les angles structurels (ASC, DSC, MC, IC) comme positions
/// synthétiques alignées sur le même contrat que les objets calculés.
fn add_angle_positions(
    input: &NatalChartInput,
    chart_objects: &[ChartObject],
    references: &CalculationReferenceData,
    house_cusps: &[crate::domain::HouseCuspFact],
    positions: &mut Vec<crate::domain::ObjectPositionFact>,
    ascendant_longitude: f64,
    mc_longitude: f64,
) -> Result<(), RuntimeError> {
    for angle in &references.angle_points {
        let Some(object) = chart_objects
            .iter()
            .find(|object| object.id == angle.chart_object_id)
        else {
            continue;
        };
        let longitude = angle_longitude(angle, ascendant_longitude, mc_longitude)?;
        let sign = crate::astrology::zodiac::sign_for_longitude(&references.signs, longitude)?;
        let house_number =
            crate::astrology::house_geometry::house_number_from_cusps(longitude, house_cusps)
                .ok_or_else(|| RuntimeError::Ephemeris("invalid angle house partition".into()))?;
        let house = house_reference_for_number(&references.houses, house_number)?;
        let horizon_position_code = angle_horizon_position_code(angle.code.as_str())?;
        let horizon_position_id = horizon_position_id(references, horizon_position_code)?;

        positions.push(crate::domain::ObjectPositionFact {
            chart_object_id: object.id,
            object_code: object.code.clone(),
            object_name: if object.name.trim().is_empty() {
                angle.full_name.clone()
            } else {
                object.name.clone()
            },
            zodiacal_reference_system_id: input.zodiacal_reference_system_id,
            coordinate_reference_system_id: input.coordinate_reference_system_id,
            sign_id: sign.id,
            sign_code: sign.code.clone(),
            sign_name: sign.name.clone(),
            house_id: Some(house.id),
            house_number: Some(house_number),
            house_name: Some(house.name.clone()),
            motion_state_id: None,
            horizon_position_id: Some(horizon_position_id),
            longitude_deg: longitude,
            latitude_deg: None,
            apparent_speed_deg_per_day: None,
            altitude_deg: None,
            is_visible: Some(matches!(
                horizon_position_code,
                "above_horizon" | "on_horizon"
            )),
            facts_json: PositionFactContext::facts_json_for_angle_position(
                sign,
                house,
                object,
                angle,
                house_cusps
                    .iter()
                    .find(|cusp| cusp.house_number == house_number)
                    .map(|cusp| cusp.longitude_deg),
                horizon_position_id,
                horizon_position_code,
            ),
        });
    }

    Ok(())
}

#[cfg(feature = "swisseph-engine")]
/// Convertit un code d'angle en longitude à partir de l'ASC et du MC calculés.
fn angle_longitude(
    angle: &AnglePointReference,
    ascendant_longitude: f64,
    mc_longitude: f64,
) -> Result<f64, RuntimeError> {
    let longitude = match angle.code.as_str() {
        "asc" => ascendant_longitude,
        "dsc" => ascendant_longitude + 180.0,
        "mc" => mc_longitude,
        "ic" => mc_longitude + 180.0,
        other => {
            return Err(RuntimeError::Ephemeris(format!(
                "unsupported angle point code {other}"
            )))
        }
    };
    Ok(crate::astrology::angles::normalize_degrees(longitude))
}

#[cfg(feature = "swisseph-engine")]
/// Classe la visibilité d'un objet selon son altitude apparente.
fn horizon_position_code_for_altitude(altitude_deg: f64) -> &'static str {
    if altitude_deg > 0.0 {
        "above_horizon"
    } else if altitude_deg < 0.0 {
        "below_horizon"
    } else {
        "on_horizon"
    }
}

#[cfg(feature = "swisseph-engine")]
/// Donne la position horizon canonique d'un angle structurel.
fn angle_horizon_position_code(angle_code: &str) -> Result<&'static str, RuntimeError> {
    match angle_code {
        "asc" | "dsc" => Ok("on_horizon"),
        "mc" => Ok("above_horizon"),
        "ic" => Ok("below_horizon"),
        other => Err(RuntimeError::Ephemeris(format!(
            "unsupported angle point code {other}"
        ))),
    }
}

#[cfg(feature = "swisseph-engine")]
/// Résout l'identifiant DB d'une position relative à l'horizon.
fn horizon_position_id(
    references: &CalculationReferenceData,
    code: &str,
) -> Result<i32, RuntimeError> {
    references
        .horizon_positions
        .iter()
        .find(|position| position.code == code)
        .map(|position| position.id)
        .ok_or_else(|| RuntimeError::Ephemeris(format!("missing horizon position code {code}")))
}

#[cfg(feature = "swisseph-engine")]
/// Résout la référence d'une maison par son numéro canonique.
fn house_reference_for_number(
    houses: &[HouseReference],
    house_number: i32,
) -> Result<&HouseReference, RuntimeError> {
    houses
        .iter()
        .find(|house| house.number == house_number)
        .ok_or_else(|| {
            RuntimeError::Ephemeris(format!(
                "missing house reference for house number {house_number}"
            ))
        })
}

/// Refuse les référentiels non encore pris en charge par l'implémentation
/// courante.
fn validate_supported_reference_systems(
    input: &NatalChartInput,
    references: &CalculationReferenceData,
) -> Result<(), RuntimeError> {
    if input.zodiacal_reference_system_id != references.tropical_zodiacal_reference_system_id {
        return Err(RuntimeError::Ephemeris(format!(
            "unsupported zodiacal_reference_system_id {}; only tropical is implemented",
            input.zodiacal_reference_system_id,
        )));
    }
    if input.coordinate_reference_system_id != references.geocentric_coordinate_reference_system_id
    {
        return Err(RuntimeError::Ephemeris(format!(
            "unsupported coordinate_reference_system_id {}; only geocentric is implemented",
            input.coordinate_reference_system_id,
        )));
    }
    Ok(())
}

#[cfg(feature = "swisseph-engine")]
fn house_system_code(code: &str) -> Result<u8, RuntimeError> {
    match code {
        "placidus" => Ok(b'P'),
        "whole_sign" => Ok(b'W'),
        "equal" => Ok(b'E'),
        "porphyry" => Ok(b'O'),
        other => Err(RuntimeError::InvalidEngineRequest(format!(
            "unsupported house system {other}"
        ))),
    }
}
