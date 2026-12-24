use astral_calculator::application::calculation_references::load_calculation_profile;
use astral_calculator::application::chart_context::{load_chart_context, ChartContextData};
use astral_calculator::astrology::ephemeris::{EphemerisEngine, SwissEphemerisEngine};
use astral_calculator::domain::{
    CalculatedChartFacts, CalculationProfileSnapshot, NatalChartInput,
};
use astral_calculator::infra::db::reference_repository::ReferenceRepository;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sqlx::postgres::PgPoolOptions;

#[derive(Deserialize)]
pub struct Matrix {
    pub cases: Vec<Case>,
}
#[derive(Deserialize)]
pub struct Case {
    #[serde(rename = "case")]
    pub code: String,
    pub date: String,
    pub time: String,
    pub location: Location,
}
#[derive(Deserialize)]
pub struct Location {
    pub latitude: f64,
    pub longitude: f64,
}
impl Case {
    pub fn instant(&self) -> DateTime<Utc> {
        format!("{}T{}Z", self.date, self.time).parse().unwrap()
    }
}

pub fn matrix() -> Vec<Case> {
    serde_json::from_str::<Matrix>(include_str!("fixtures/calculation/natal_matrix.json"))
        .unwrap()
        .cases
}

pub struct Setup {
    pub repo: ReferenceRepository,
    pub engine: SwissEphemerisEngine,
    pub context: ChartContextData,
    pub profiles: Vec<CalculationProfileSnapshot>,
}

impl Setup {
    pub async fn new() -> Self {
        let pool = PgPoolOptions::new()
            .max_connections(2)
            .connect(&std::env::var("DATABASE_URL").expect("isolated DATABASE_URL required"))
            .await
            .unwrap();
        let repo = ReferenceRepository::new(pool);
        let version: i32 = sqlx::query_scalar(
            "SELECT id FROM astral_reference_versions WHERE version = 'calculation_2026_v1'",
        )
        .fetch_one(repo.pool())
        .await
        .unwrap();
        let house = repo.house_system_id_by_code("placidus").await.unwrap();
        let context = load_chart_context(&repo, version, house).await.unwrap();
        let mut profiles = Vec::new();
        for code in ["traditional", "modern"] {
            profiles.push(
                load_calculation_profile(&repo, version, code)
                    .await
                    .unwrap(),
            );
        }
        let engine = SwissEphemerisEngine::new(
            std::env::var_os("ASTRAL_EPHEMERIS_PATH").expect("isolated ephemeris required"),
        );
        Self {
            repo,
            engine,
            context,
            profiles,
        }
    }

    pub async fn input(&self, case: &Case) -> NatalChartInput {
        NatalChartInput {
            subject_label: None,
            birth_datetime_utc: case.instant(),
            latitude_deg: case.location.latitude,
            longitude_deg: case.location.longitude,
            altitude_m: None,
            reference_version_id: self.context.reference_version_id,
            calculation_profile_id: None,
            zodiacal_reference_system_id: self
                .repo
                .zodiacal_reference_system_id_by_key("tropical")
                .await
                .unwrap(),
            coordinate_reference_system_id: self
                .context
                .references
                .geocentric_coordinate_reference_system_id,
            house_system_id: self.context.house_system.id,
            product_code: None,
            language_code: None,
            client_idempotency_key: None,
        }
    }

    pub fn chart(&self, input: &NatalChartInput) -> CalculatedChartFacts {
        self.engine
            .calculate_chart(
                input,
                &self.context.chart_objects,
                &self.context.aspect_definitions,
                &self.context.house_system,
                &self.context.references,
            )
            .unwrap()
    }
}

pub fn relocate(
    position: &mut astral_calculator::domain::ObjectPositionFact,
    longitude: f64,
    setup: &Setup,
    cusps: &[astral_calculator::domain::HouseCuspFact],
) {
    let longitude = longitude.rem_euclid(360.0);
    let sign = &setup.context.references.signs[(longitude / 30.0) as usize];
    position.longitude_deg = longitude;
    position.sign_id = sign.id;
    position.sign_code = sign.code.clone();
    position.sign_name = sign.name.clone();
    let number =
        astral_calculator::astrology::house_geometry::house_number_from_cusps(longitude, cusps);
    let house = number.and_then(|n| {
        setup
            .context
            .references
            .houses
            .iter()
            .find(|h| h.number == n)
    });
    position.house_number = number;
    position.house_id = house.map(|h| h.id);
    position.house_name = house.map(|h| h.name.clone());
}

pub fn refresh_aspects(
    chart: &mut CalculatedChartFacts,
    setup: &Setup,
    profile: &CalculationProfileSnapshot,
) {
    chart.aspects = astral_calculator::astrology::aspects::profile_aspect_facts(
        &chart.positions,
        &setup.context.aspect_definitions,
        profile,
        astral_calculator::astrology::profile::ProfileContext::Natal,
    )
    .unwrap();
}
