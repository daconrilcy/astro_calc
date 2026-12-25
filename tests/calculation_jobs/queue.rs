use std::{str::FromStr, time::Duration};

use sqlx::{Connection, PgConnection, postgres::PgConnectOptions};
use uuid::Uuid;

pub(super) struct Queue {
    name: String,
    admin: PgConnectOptions,
    options: PgConnectOptions,
}

fn recipe_options(url: &str, expected: &str) -> PgConnectOptions {
    let (prefix, suffix) = expected.split_once('_').expect("recipe database name");
    assert!(
        prefix.starts_with('p')
            && prefix.len() > 1
            && prefix[1..].bytes().all(|c| c.is_ascii_digit())
    );
    assert!(
        !suffix.is_empty()
            && suffix
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    );
    let parsed = reqwest::Url::parse(url).expect("recipe URL");
    assert!(
        parsed.query().is_none() && parsed.fragment().is_none(),
        "recipe URL overrides are forbidden"
    );
    assert!(matches!(parsed.scheme(), "postgres" | "postgresql"));
    assert!(
        matches!(
            parsed.host_str(),
            Some("localhost" | "127.0.0.1" | "postgres")
        ) || parsed
            .host_str()
            .is_some_and(|host| host.starts_with("p9_") || host.starts_with("p10_"))
    );
    assert_eq!(parsed.path().trim_start_matches('/'), expected);
    let options = PgConnectOptions::from_str(url).expect("recipe connection options");
    assert_eq!(Some(options.get_host()), parsed.host_str());
    assert_eq!(options.get_port(), parsed.port().unwrap_or(5432));
    assert!(options.get_socket().is_none(), "recipe socket forbidden");
    assert_eq!(options.get_database(), Some(expected));
    options
}

type Gate = (
    tokio::sync::oneshot::Sender<String>,
    tokio::sync::oneshot::Receiver<()>,
);

fn create_task(
    url: String,
    expected: String,
    gate: Option<Gate>,
) -> tokio::sync::oneshot::Receiver<Queue> {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    // The creation thread survives cancellation of the caller and its runtime.
    // If delivery fails, the returned guard is dropped on this thread.
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let queue = runtime.block_on(Queue::create_owned(&url, &expected, gate));
        let _ = sender.send(queue);
    });
    receiver
}

impl Queue {
    pub(super) async fn create(url: &str, expected: &str) -> Self {
        let url = url.to_owned();
        let expected = expected.to_owned();
        create_task(url, expected, None)
            .await
            .expect("recipe clone task")
    }

    async fn create_owned(url: &str, expected: &str, gate: Option<Gate>) -> Self {
        let options = recipe_options(url, expected);
        let admin = options.clone().database("postgres");
        let name = format!("{expected}_q_{}", Uuid::new_v4().simple());
        assert!(name.len() <= 63, "recipe database name too long");
        let mut connection = PgConnection::connect_with(&admin).await.unwrap();
        let identity: (String, bool, i64) = sqlx::query_as(
            "SELECT current_database(), pg_get_userbyid(datdba)=current_user, pg_database_size(oid)
             FROM pg_database WHERE datname=$1",
        )
        .bind(expected)
        .fetch_one(&mut connection)
        .await
        .unwrap();
        assert_eq!(identity.0, "postgres");
        assert!(identity.1, "recipe database must be owned by the test role");
        assert!(
            identity.2 <= 256 * 1024 * 1024,
            "recipe template exceeds 256 MiB"
        );
        sqlx::query("SET statement_timeout = '30s'")
            .execute(&mut connection)
            .await
            .unwrap();
        sqlx::query("SET lock_timeout = '3s'")
            .execute(&mut connection)
            .await
            .unwrap();
        // PostgreSQL refuses the copy if another session is connected to the template.
        // Never terminate or reconfigure sessions on the template.
        sqlx::query(&format!(
            "CREATE DATABASE \"{name}\" TEMPLATE \"{expected}\""
        ))
        .execute(&mut connection)
        .await
        .expect("recipe template must be dedicated and have no open connections");
        let queue = Self {
            options: options.database(&name).application_name(&name),
            name,
            admin,
        };
        if let Some((created, resume)) = gate {
            let _ = created.send(queue.name.clone());
            let _ = resume.await;
        }
        let mut copy = queue.observer().await;
        let identity: (String, String) =
            sqlx::query_as("SELECT current_database(), current_schema()")
                .fetch_one(&mut copy)
                .await
                .unwrap();
        assert_eq!(identity, (queue.name.clone(), "public".into()));
        let ready: bool = sqlx::query_scalar(
            "SELECT to_regclass('public.llm_jobs') IS NOT NULL
              AND to_regclass('public.llm_protected_run_ids') IS NOT NULL
              AND to_regclass('public.llm_generation_steps') IS NOT NULL",
        )
        .fetch_one(&mut copy)
        .await
        .unwrap();
        assert!(ready, "recipe template must be imported through 009");
        // Only the private copy is changed. Existing template jobs cannot be claimed.
        sqlx::query("DELETE FROM public.llm_jobs")
            .execute(&mut copy)
            .await
            .unwrap();
        queue
    }

    pub(super) fn options(&self) -> PgConnectOptions {
        self.options.clone()
    }

    pub(super) async fn observer(&self) -> PgConnection {
        PgConnection::connect_with(&self.options).await.unwrap()
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        let name = self.name.clone();
        let report_name = name.clone();
        let admin = self.admin.clone();
        let result = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            runtime.block_on(async move {
                tokio::time::timeout(Duration::from_secs(10), async move {
                    let mut connection = PgConnection::connect_with(&admin).await?;
                    // FORCE applies only to the uniquely named database created above.
                    sqlx::query("SET lock_timeout = '3s'")
                        .execute(&mut connection)
                        .await?;
                    sqlx::query(&format!("DROP DATABASE \"{name}\" WITH (FORCE)"))
                        .execute(&mut connection)
                        .await?;
                    Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
                })
                .await?
            })
        })
        .join();
        if !matches!(result, Ok(Ok(()))) && !std::thread::panicking() {
            panic!("cannot remove test database {report_name}: {result:?}");
        }
    }
}

#[tokio::test]
async fn live_queues_do_not_claim_each_others_jobs() {
    use super::harness::{Harness, SECRET_A, id, unique};

    let (a, b) = tokio::join!(Harness::new(), Harness::new());
    let (status_a, response_a) = a
        .submit(
            "queue-a",
            SECRET_A,
            &unique(),
            &a.example("natal_simplified"),
        )
        .await;
    let (status_b, response_b) = b
        .submit(
            "queue-b",
            SECRET_A,
            &unique(),
            &b.example("natal_simplified"),
        )
        .await;
    assert_eq!((status_a, status_b), (202, 202));
    let (run_a, run_b) = (id(&response_a), id(&response_b));
    let mut observer = a.observer().await;
    let visible: i64 = sqlx::query_scalar("SELECT count(*) FROM llm_jobs WHERE run_id=$1")
        .bind(run_b)
        .fetch_one(&mut observer)
        .await
        .unwrap();
    assert_eq!(visible, 0);
    let jobs_a = a.state.job_persistence.as_ref().unwrap();
    let jobs_b = b.state.job_persistence.as_ref().unwrap();
    assert_eq!(
        jobs_a
            .claim_next_queued_job("a", 60)
            .await
            .unwrap()
            .unwrap()
            .run_id,
        run_a
    );
    assert!(
        jobs_a
            .claim_next_queued_job("a", 60)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        jobs_b
            .claim_next_queued_job("b", 60)
            .await
            .unwrap()
            .unwrap()
            .run_id,
        run_b
    );
    assert!(
        jobs_b
            .claim_next_queued_job("b", 60)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn missing_queue_never_reconnects_to_template() {
    use super::harness::Harness;
    use sqlx::Connection;

    let h = Harness::new().await;
    let options = (*h.pool.connect_options()).clone();
    let mut observer = h.observer().await;
    sqlx::query("DROP TABLE public.llm_jobs")
        .execute(&mut observer)
        .await
        .unwrap();
    assert!(
        sqlx::query("SELECT * FROM llm_jobs")
            .execute(&mut observer)
            .await
            .is_err()
    );
    let pool = sqlx::postgres::PgPoolOptions::new()
        .connect_with(options.clone())
        .await
        .unwrap();
    assert!(
        sqlx::query("SELECT * FROM llm_jobs")
            .execute(&pool)
            .await
            .is_err()
    );
    let mut fresh = sqlx::PgConnection::connect_with(&options).await.unwrap();
    assert!(
        sqlx::query("SELECT * FROM llm_jobs")
            .execute(&mut fresh)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn copies_are_removed_after_success_and_panic() {
    use super::harness::Harness;

    let admin = recipe_admin();
    let mut connection = PgConnection::connect_with(&admin).await.unwrap();
    for panic in [false, true] {
        let harness = Harness::new().await;
        let name: String = sqlx::query_scalar("SELECT current_database()")
            .fetch_one(&harness.pool)
            .await
            .unwrap();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _owned = harness;
            assert!(!panic, "intentional fixture panic");
        }));
        assert_eq!(result.is_err(), panic);
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_database WHERE datname=$1)")
                .bind(name)
                .fetch_one(&mut connection)
                .await
                .unwrap();
        assert!(!exists);
    }
}

fn recipe_admin() -> PgConnectOptions {
    recipe_options(
        &std::env::var("DATABASE_URL").unwrap(),
        &std::env::var("ASTRAL_CALCULATION_TEST_DATABASE").unwrap(),
    )
    .database("postgres")
}

#[test]
fn rejects_destination_overrides_without_connecting() {
    let base = "postgres://user:pass@127.0.0.1:26459/p123_test";
    let options = recipe_options(base, "p123_test");
    assert_eq!(options.get_host(), "127.0.0.1");
    assert_eq!(options.get_port(), 26459);
    for suffix in [
        "?host=example.com",
        "?hostaddr=192.0.2.1",
        "?port=5432",
        "?socket=/tmp",
        "?dbname=other",
        "#fragment",
    ] {
        let url = format!("{base}{suffix}");
        assert!(std::panic::catch_unwind(|| recipe_options(&url, "p123_test")).is_err());
    }
}

#[tokio::test]
async fn cancelled_initialization_removes_its_copy() {
    let url = std::env::var("DATABASE_URL").unwrap();
    let expected = std::env::var("ASTRAL_CALCULATION_TEST_DATABASE").unwrap();
    let mut admin = PgConnection::connect_with(&recipe_admin()).await.unwrap();
    let (created_tx, created_rx) = tokio::sync::oneshot::channel();
    let (resume_tx, resume_rx) = tokio::sync::oneshot::channel();
    let caller = tokio::spawn(async move {
        create_task(url, expected, Some((created_tx, resume_rx)))
            .await
            .unwrap()
    });
    let name = tokio::time::timeout(Duration::from_secs(30), created_rx)
        .await
        .unwrap()
        .unwrap();
    caller.abort();
    let _ = caller.await;
    resume_tx.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let exists: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_database WHERE datname=$1)")
                    .bind(&name)
                    .fetch_one(&mut admin)
                    .await
                    .unwrap();
            if !exists {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("cancelled clone was not removed");
}
