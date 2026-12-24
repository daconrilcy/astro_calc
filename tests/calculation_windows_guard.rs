use sqlx::{postgres::PgPoolOptions, PgPool};

pub async fn recipe_pool() -> PgPool {
    let url = std::env::var("DATABASE_URL").expect("isolated DATABASE_URL required");
    let expected =
        std::env::var("ASTRAL_CALCULATION_TEST_DATABASE").expect("recipe database required");
    let valid = expected.split_once('_').is_some_and(|(prefix, suffix)| {
        prefix
            .strip_prefix('p')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            && !suffix.is_empty()
    });
    assert!(valid, "invalid recipe database name");
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .connect(&url)
        .await
        .unwrap();
    let identity: (String, String) = sqlx::query_as("SELECT current_database(), current_schema()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(identity, (expected, "public".into()));
    pool
}
