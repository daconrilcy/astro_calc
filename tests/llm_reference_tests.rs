mod horoscope_reference;
mod llm_reference_support;
mod natal_reference;

#[tokio::test]
async fn sites_01_to_05_reading_routes() {
    natal_reference::reading_routes().await;
}

#[tokio::test]
async fn site_06_explanations_and_calculations() {
    natal_reference::explanations_and_calculations().await;
}
#[path = "horoscope_reference/transport.rs"]
mod reference_transport;

mod natal_reference_transport;
#[tokio::test]
async fn sites_01_to_05_local_transport() {
    natal_reference::reading_transport().await;
}
mod natal_reference_fixtures;

mod natal_reference_inspection;
#[tokio::test]
async fn inspection_without_reading() {
    natal_reference_inspection::inspect_without_reading().await;
}

mod natal_reference_openai;
#[tokio::test]
async fn site_06_local_transport() {
    natal_reference::explanation_transport().await;
}
