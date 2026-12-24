use astral_llm_infra::{calculator_client::NatalCalculationReply, CalculatorClient};
use serde_json::{json, Value};
use sqlx::PgPool;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IdentityCase {
    WrongDay,
    MissingSecond,
    Fold,
}

pub struct IdentityFixture {
    pub response: Value,
    pub requested: Value,
    pub foreign_precision: Value,
    pub requested_precision: Value,
}

pub async fn fixture(pool: &PgPool, exact: bool, case: IdentityCase) -> IdentityFixture {
    let technical = "p9-c1-identity";
    let (url, server) = crate::start_calculator(pool.clone(), technical, 10).await;
    let version: i32 = sqlx::query_scalar(
        "SELECT id FROM astral_reference_versions WHERE version='calculation_2026_v1'",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    let key: String = sqlx::query_scalar("SELECT gen_random_uuid()::text")
        .fetch_one(pool)
        .await
        .unwrap();
    let secret = "0123456789abcdef0123456789abcdef";
    let precision = |date: &str| {
        if exact {
            json!({"precision":"exact","time":"12:00:00","timezone":"UTC","utc_offset_seconds":null})
        } else if case == IdentityCase::Fold {
            json!({"precision":"approximate","time":"01:15:01","timezone":"America/New_York","utc_offset_seconds":-14400,
                "interval":{"start":"2024-11-03T01:15:00","end":"2024-11-03T01:15:03"}})
        } else {
            json!({"precision":"approximate","time":"12:00:01","timezone":"UTC","utc_offset_seconds":null,
            "interval":{"start":format!("{date}T12:00:00"),"end":format!("{date}T12:00:03")}})
        }
    };
    let envelope = |date: &str| {
        json!({
            "request_contract_version":"astro_simplified_natal_request_v2", "calculation_type":"natal",
            "request":{"subject_label":null,"selection":{"astrology_profile":"traditional",
                "reference_version_id":version,"interpretation_profile_code":"natal_simplified","predictive_profile_code":null},
                "input":{"date":date,"precision":precision(date),"systems":{"zodiacal_reference_system":"tropical",
                    "coordinate_reference_system":"geocentric","house_system":"placidus"},"location":null}},
            "projection_level":"compact","language_code":"fr"
        })
    };
    let requested_date = if case == IdentityCase::Fold {
        "2024-11-03"
    } else {
        "2000-01-01"
    };
    let source_date = if case == IdentityCase::WrongDay {
        "2000-01-02"
    } else {
        requested_date
    };
    let client = CalculatorClient::new(url, Some(technical.into()), 30_000).unwrap();
    let mut resume = false;
    let mut response = loop {
        match client
            .for_job(secret, secret, &key, resume)
            .calculate_simplified_natal(&envelope(source_date))
            .await
            .unwrap()
        {
            NatalCalculationReply::Complete(value) => break value,
            NatalCalculationReply::Progress { .. } => resume = true,
        }
    };
    let foreign_precision = precision(source_date);
    let requested_precision = precision(requested_date);
    if !exact {
        response["result"]["precision"] = requested_precision.clone();
    }
    if case == IdentityCase::MissingSecond {
        let mut first = response["result"]["window"][0].clone();
        let mut second = first.clone();
        first["end"] = json!("2000-01-01T12:00:01Z");
        second["start"] = json!("2000-01-01T12:00:02Z");
        response["result"]["window"] = json!([first, second]);
        response["result"]["facts"]["observed_seconds"] = json!(2);
    }
    if case == IdentityCase::Fold {
        assert_eq!(response["result"]["window"].as_array().unwrap().len(), 2);
    }
    crate::remove_window(pool, &key).await;
    server.abort();
    IdentityFixture {
        response,
        requested: envelope(requested_date),
        foreign_precision,
        requested_precision,
    }
}
