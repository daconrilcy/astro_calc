use astral_calculator::application::ports::{
    WindowAccess, WindowAdvance, WindowIdentity, WindowLimits, WindowReservation, WindowState,
    WindowStore, WindowStoreError,
};
use astral_calculator::infra::db::window_repository::WindowRepository;
use chrono::{Duration, TimeZone, Utc};
use serde_json::json;
use sqlx::postgres::PgPoolOptions;

fn access(scope: u128, key: u8) -> WindowAccess {
    WindowAccess {
        scope_hash: format!("{scope:064x}"),
        key_hash: format!("{key:064x}"),
        secret_hash: Some(format!("{:064x}", 42)),
    }
}

fn identity() -> WindowIdentity {
    WindowIdentity {
        identity_hash: format!("{:064x}", 77),
        versions: json!({"rules": "v1"}),
        provenance: json!({"source": "swiss"}),
    }
}

fn acquired(result: WindowReservation) -> astral_calculator::application::ports::WindowSnapshot {
    match result {
        WindowReservation::Acquired(snapshot) => snapshot,
        WindowReservation::Existing(_) => panic!("unexpected existing window"),
    }
}

#[tokio::test]
async fn calculation_windows_storage() {
    let admin = crate::calculation_windows_guard::recipe_pool().await;
    let url = std::env::var("DATABASE_URL").unwrap();
    let scope = Utc::now().timestamp_nanos_opt().unwrap() as u128;
    let schema = format!("p6_window_test_{scope:x}");
    sqlx::query(&format!("CREATE SCHEMA {schema}"))
        .execute(&admin)
        .await
        .unwrap();
    let migration =
        include_str!("../astral_calculator/src/infra/db/migrations/006_calculation_windows.sql")
            .replace("public.", &format!("{schema}."));
    sqlx::raw_sql(&migration).execute(&admin).await.unwrap();
    let search_path = format!("SET search_path TO {schema}");
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .after_connect(move |connection, _| {
            let query = search_path.clone();
            Box::pin(async move {
                sqlx::query(&query).execute(connection).await?;
                Ok(())
            })
        })
        .connect(&url)
        .await
        .unwrap();
    let repo = WindowRepository::new(pool.clone());
    let access = access(scope, 1);
    let identity = identity();
    let now = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
    let day = Duration::hours(24);
    let limits = WindowLimits {
        scope_count: 10,
        global_count: 10000,
        scope_bytes: 100000,
        global_bytes: 100000000,
    };
    let (a, b) = tokio::join!(
        repo.reserve(&access, &identity, None, &limits, now, day, day),
        repo.reserve(&access, &identity, None, &limits, now, day, day),
    );
    let (initial, duplicate) = match (a.unwrap(), b.unwrap()) {
        (WindowReservation::Acquired(a), WindowReservation::Existing(b))
        | (WindowReservation::Existing(b), WindowReservation::Acquired(a)) => (a, b),
        _ => panic!("reservation must be unique"),
    };
    assert_eq!(initial.id, duplicate.id);

    let mut wrong = access.clone();
    wrong.secret_hash = Some(format!("{:064x}", 43));
    assert!(matches!(
        repo.inspect(&wrong, now).await,
        Err(WindowStoreError::Unauthorized)
    ));
    assert!(matches!(
        repo.reserve(&wrong, &identity, None, &limits, now, day, day)
            .await,
        Err(WindowStoreError::Unauthorized)
    ));
    let mut conflict = identity.clone();
    conflict.identity_hash = format!("{:064x}", 78);
    assert!(matches!(
        repo.reserve(&access, &conflict, None, &limits, now, day, day)
            .await,
        Err(WindowStoreError::Conflict)
    ));

    // Dropping a transaction before commit must leave the previous checkpoint intact.
    let mut interrupted = pool.begin().await.unwrap();
    sqlx::query("UPDATE astral_calculation_windows SET cursor=12, revision=revision+1 WHERE id=$1")
        .bind(initial.id)
        .execute(&mut *interrupted)
        .await
        .unwrap();
    drop(interrupted);
    let before = repo.inspect(&access, now).await.unwrap().unwrap();
    assert_eq!((before.cursor, before.revision), (0, 0));
    let block = WindowAdvance {
        cursor: 900,
        aggregate: json!({"segments":[[0,900]]}),
        completed: false,
    };
    let competing = WindowAdvance {
        cursor: 800,
        aggregate: json!({"segments":[[0,800]]}),
        completed: false,
    };
    let (a, b) = tokio::join!(
        repo.advance(&access, &identity, &initial, &block, &limits, now, day, day),
        repo.advance(&access, &identity, &initial, &competing, &limits, now, day, day),
    );
    let a = a.unwrap();
    let b = b.unwrap();
    assert_eq!(
        (a.cursor, a.revision, a.aggregate.clone()),
        (b.cursor, b.revision, b.aggregate)
    );
    assert_eq!(a.revision, 1);
    let replay = repo
        .advance(&access, &identity, &initial, &block, &limits, now, day, day)
        .await
        .unwrap();
    assert_eq!(replay.cursor, a.cursor);
    let final_block = WindowAdvance {
        cursor: 1000,
        aggregate: json!({"segments":[[0,1000]]}),
        completed: true,
    };
    let complete = repo
        .advance(&access, &identity, &a, &final_block, &limits, now, day, day)
        .await
        .unwrap();
    assert_eq!(complete.state, WindowState::Completed);
    assert_eq!(
        repo.inspect(&access, now).await.unwrap().unwrap().aggregate,
        complete.aggregate
    );

    let expired = repo.inspect(&access, now + day).await.unwrap().unwrap();
    assert_eq!(expired.state, WindowState::Expired);
    assert!(expired.aggregate.is_none() && expired.identity.is_none());
    assert!(matches!(
        repo.inspect(&wrong, now + day).await,
        Err(WindowStoreError::Unauthorized)
    ));
    assert!(repo
        .inspect(&access, now + day * 2)
        .await
        .unwrap()
        .is_none());

    let new = acquired(
        repo.reserve(&access, &identity, None, &limits, now, day, day)
            .await
            .unwrap(),
    );
    assert_ne!(new.id, initial.id);
    assert!(matches!(
        repo.advance(&access, &identity, &initial, &block, &limits, now, day, day)
            .await,
        Err(WindowStoreError::Missing)
    ));
    let mut stale_version = identity.clone();
    stale_version.versions = json!({"rules": "old"});
    assert!(matches!(
        repo.advance(
            &access,
            &stale_version,
            &initial,
            &block,
            &limits,
            now,
            day,
            day
        )
        .await,
        Err(WindowStoreError::Missing)
    ));
    assert!(matches!(
        repo.invalidate(&access, &stale_version, &initial, now, day)
            .await,
        Err(WindowStoreError::Missing)
    ));
    let mut changed = identity.clone();
    changed.versions = json!({"rules": "v2"});
    assert!(matches!(
        repo.reserve(&access, &changed, None, &limits, now, day, day)
            .await,
        Err(WindowStoreError::VersionChanged)
    ));
    let invalid = repo.inspect(&access, now).await.unwrap().unwrap();
    assert_eq!(invalid.state, WindowState::Invalidated);
    assert!(invalid.aggregate.is_none() && invalid.identity.is_none());
    assert!(repo.inspect(&access, now + day).await.unwrap().is_none());

    let one = WindowLimits {
        scope_count: 1,
        ..limits
    };
    let other = self::access(scope, 2);
    let third = self::access(scope, 3);
    let (a, b) = tokio::join!(
        repo.reserve(&other, &identity, None, &one, now, day, day),
        repo.reserve(&third, &identity, None, &one, now, day, day),
    );
    assert!(matches!(
        (&a, &b),
        (
            Ok(WindowReservation::Acquired(_)),
            Err(WindowStoreError::ScopeQuota)
        ) | (
            Err(WindowStoreError::ScopeQuota),
            Ok(WindowReservation::Acquired(_))
        )
    ));
    let global = WindowLimits {
        global_count: 0,
        ..limits
    };
    assert!(matches!(
        repo.reserve(
            &self::access(scope + 1, 4),
            &identity,
            None,
            &global,
            now,
            day,
            day
        )
        .await,
        Err(WindowStoreError::GlobalQuota)
    ));
    let no_bytes = WindowLimits {
        scope_bytes: 0,
        ..limits
    };
    assert!(matches!(
        repo.reserve(
            &self::access(scope + 1, 4),
            &identity,
            None,
            &no_bytes,
            now,
            day,
            day
        )
        .await,
        Err(WindowStoreError::ScopeQuota)
    ));
    let race_access = self::access(scope + 2, 5);
    let race = acquired(
        repo.reserve(&race_access, &identity, None, &limits, now, day, day)
            .await
            .unwrap(),
    );
    let inspected = repo.inspect(&race_access, now).await.unwrap().unwrap();
    assert_eq!(inspected.id, race.id);
    let advance = WindowAdvance {
        cursor: 1,
        aggregate: json!({"test": true}),
        completed: false,
    };
    assert!(matches!(
        repo.advance(
            &race_access,
            &identity,
            &inspected,
            &advance,
            &limits,
            now + day,
            day,
            day
        )
        .await,
        Err(WindowStoreError::Expired)
    ));
    assert!(matches!(
        repo.invalidate(&race_access, &identity, &inspected, now + day, day)
            .await,
        Err(WindowStoreError::Expired)
    ));
    repo.maintain(now + day * 2, day, 1000).await.unwrap();
    assert!(repo.inspect(&other, now + day * 2).await.unwrap().is_none());
    assert!(repo.inspect(&third, now + day * 2).await.unwrap().is_none());
    assert!(matches!(
        repo.reserve(
            &race_access,
            &identity,
            Some(&inspected),
            &limits,
            now + day * 2,
            day,
            day
        )
        .await,
        Err(WindowStoreError::Missing)
    ));
    assert!(repo
        .inspect(&race_access, now + day * 2)
        .await
        .unwrap()
        .is_none());
    assert!(matches!(
        repo.advance(
            &race_access,
            &identity,
            &inspected,
            &advance,
            &limits,
            now + day * 2,
            day,
            day
        )
        .await,
        Err(WindowStoreError::Missing)
    ));
    assert!(matches!(
        repo.invalidate(&race_access, &identity, &inspected, now + day * 2, day)
            .await,
        Err(WindowStoreError::Missing)
    ));
    let mut replacement_access = race_access.clone();
    replacement_access.secret_hash = Some(format!("{:064x}", 123));
    let replacement = acquired(
        repo.reserve(
            &replacement_access,
            &identity,
            None,
            &limits,
            now + day * 2,
            day,
            day,
        )
        .await
        .unwrap(),
    );
    assert_ne!(replacement.id, race.id);
    {
        let now = now + day * 2;
        assert!(matches!(
            repo.advance(
                &race_access,
                &identity,
                &inspected,
                &advance,
                &limits,
                now,
                day,
                day
            )
            .await,
            Err(WindowStoreError::Missing)
        ));
        assert!(matches!(
            repo.invalidate(&race_access, &identity, &inspected, now, day)
                .await,
            Err(WindowStoreError::Missing)
        ));
    }
    assert!(matches!(
        repo.reserve(
            &race_access,
            &identity,
            Some(&inspected),
            &limits,
            now + day * 2,
            day,
            day
        )
        .await,
        Err(WindowStoreError::Missing)
    ));
    acquired(
        repo.reserve(&other, &identity, None, &limits, now + day * 2, day, day)
            .await
            .unwrap(),
    );
    pool.close().await;
    sqlx::query(&format!("DROP SCHEMA {schema} CASCADE"))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}
