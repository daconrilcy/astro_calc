use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use serde_json::Value;
use sqlx::{postgres::PgPool, FromRow, Postgres, Transaction};

use crate::application::ports::{
    WindowAccess, WindowAdvance, WindowIdentity, WindowLimits, WindowReservation, WindowSnapshot,
    WindowState, WindowStore, WindowStoreError,
};
use crate::shared::error::RuntimeError;

type Result<T> = std::result::Result<T, WindowStoreError>;
type Tx<'a> = Transaction<'a, Postgres>;

#[derive(Clone)]
pub struct WindowRepository {
    pool: PgPool,
}

impl WindowRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn transaction(&self) -> Result<Tx<'_>> {
        let mut tx = self.pool.begin().await?;
        // Serialize quota accounting and all mutations across application processes.
        sqlx::query("SELECT pg_advisory_xact_lock(684692172110::bigint)")
            .execute(&mut *tx)
            .await?;
        Ok(tx)
    }
}

impl From<sqlx::Error> for WindowStoreError {
    fn from(error: sqlx::Error) -> Self {
        Self::Backend(RuntimeError::Database(error))
    }
}

#[derive(FromRow)]
struct Row {
    id: i64,
    secret_hash: Option<String>,
    identity_hash: String,
    versions_json: Option<Value>,
    provenance_json: Option<Value>,
    state: String,
    cursor: i64,
    revision: i64,
    aggregate_json: Option<Value>,
    expires_at: DateTime<Utc>,
    purge_at: DateTime<Utc>,
}

impl Row {
    fn snapshot(&self) -> Result<WindowSnapshot> {
        let state = match self.state.as_str() {
            "received" => WindowState::Received,
            "running" => WindowState::Running,
            "completed" => WindowState::Completed,
            "invalidated" => WindowState::Invalidated,
            "expired" => WindowState::Expired,
            _ => return Err(WindowStoreError::Invalid),
        };
        Ok(WindowSnapshot {
            id: self.id,
            cursor: self.cursor,
            revision: self.revision,
            state,
            identity: self
                .versions_json
                .as_ref()
                .zip(self.provenance_json.as_ref())
                .map(|(versions, provenance)| WindowIdentity {
                    identity_hash: self.identity_hash.clone(),
                    versions: versions.clone(),
                    provenance: provenance.clone(),
                }),
            aggregate: self.aggregate_json.clone(),
            expires_at: self.expires_at,
        })
    }

    fn check_identity(&self, identity: &WindowIdentity) -> Result<()> {
        if self.identity_hash != identity.identity_hash {
            return Err(WindowStoreError::Conflict);
        }
        Ok(())
    }

    fn same_version(&self, identity: &WindowIdentity) -> bool {
        self.versions_json.as_ref() == Some(&identity.versions)
            && self.provenance_json.as_ref() == Some(&identity.provenance)
    }
}

fn digest_valid(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn validate_access(access: &WindowAccess) -> Result<()> {
    if !digest_valid(&access.scope_hash)
        || !digest_valid(&access.key_hash)
        || access
            .secret_hash
            .as_deref()
            .is_some_and(|s| !digest_valid(s))
    {
        return Err(WindowStoreError::Invalid);
    }
    Ok(())
}

fn validate_identity(identity: &WindowIdentity) -> Result<()> {
    if !digest_valid(&identity.identity_hash)
        || !identity.versions.is_object()
        || !identity.provenance.is_object()
    {
        return Err(WindowStoreError::Invalid);
    }
    Ok(())
}

fn secret_matches(stored: Option<&str>, provided: Option<&str>) -> bool {
    match (stored, provided) {
        (None, None) => true,
        (Some(a), Some(b)) if a.len() == b.len() => {
            a.bytes()
                .zip(b.bytes())
                .fold(0u8, |difference, (x, y)| difference | (x ^ y))
                == 0
        }
        _ => false,
    }
}

async fn load(tx: &mut Tx<'_>, access: &WindowAccess, id: Option<i64>) -> Result<Option<Row>> {
    validate_access(access)?;
    let row = sqlx::query_as::<_, Row>(
        "SELECT id, secret_hash, identity_hash, versions_json, provenance_json, state, cursor,
                revision, aggregate_json, expires_at, purge_at
         FROM astral_calculation_windows WHERE scope_hash = $1 AND key_hash = $2
         AND ($3::bigint IS NULL OR id=$3) FOR UPDATE",
    )
    .bind(&access.scope_hash)
    .bind(&access.key_hash)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(row) = &row {
        if !secret_matches(row.secret_hash.as_deref(), access.secret_hash.as_deref()) {
            return Err(WindowStoreError::Unauthorized);
        }
    }
    Ok(row)
}

fn deadlines(
    now: DateTime<Utc>,
    ttl: Duration,
    retention: Duration,
) -> Result<(DateTime<Utc>, DateTime<Utc>)> {
    if ttl <= Duration::zero() || retention <= Duration::zero() {
        return Err(WindowStoreError::Invalid);
    }
    let expires = now
        .checked_add_signed(ttl)
        .ok_or(WindowStoreError::Invalid)?;
    let purge = expires
        .checked_add_signed(retention)
        .ok_or(WindowStoreError::Invalid)?;
    Ok((expires, purge))
}

async fn scrub(
    tx: &mut Tx<'_>,
    row: &mut Row,
    state: &str,
    expires: DateTime<Utc>,
    purge: DateTime<Utc>,
) -> Result<()> {
    sqlx::query(
        "UPDATE astral_calculation_windows SET state=$2, cursor=0, revision=revision+1,
         versions_json=NULL, provenance_json=NULL, aggregate_json=NULL, stored_bytes=0,
         touched_at=$3, expires_at=$3, purge_at=$4 WHERE id=$1",
    )
    .bind(row.id)
    .bind(state)
    .bind(expires)
    .bind(purge)
    .execute(&mut **tx)
    .await?;
    row.state = state.to_owned();
    row.cursor = 0;
    row.revision += 1;
    row.versions_json = None;
    row.provenance_json = None;
    row.aggregate_json = None;
    row.expires_at = expires;
    row.purge_at = purge;
    Ok(())
}

async fn expire(tx: &mut Tx<'_>, row: &mut Row, now: DateTime<Utc>) -> Result<bool> {
    if now >= row.purge_at {
        sqlx::query("DELETE FROM astral_calculation_windows WHERE id=$1")
            .bind(row.id)
            .execute(&mut **tx)
            .await?;
        return Ok(false);
    }
    if now >= row.expires_at && row.state != "expired" && row.state != "invalidated" {
        let expires = row.expires_at;
        let purge = row.purge_at;
        scrub(tx, row, "expired", expires, purge).await?;
    }
    Ok(true)
}

async fn generation(
    tx: &mut Tx<'_>,
    access: &WindowAccess,
    previous: &WindowSnapshot,
    now: DateTime<Utc>,
) -> Result<Row> {
    let mut row = load(tx, access, Some(previous.id))
        .await?
        .ok_or(WindowStoreError::Missing)?;
    if !expire(tx, &mut row, now).await? {
        return Err(WindowStoreError::Missing);
    }
    match row.state.as_str() {
        "expired" => Err(WindowStoreError::Expired),
        "invalidated" => Err(WindowStoreError::VersionChanged),
        _ => Ok(row),
    }
}

fn bytes(identity: &WindowIdentity, aggregate: Option<&Value>) -> Result<i64> {
    let encoded = serde_json::to_vec(&(&identity.versions, &identity.provenance, aggregate))
        .map_err(RuntimeError::from)?;
    i64::try_from(encoded.len()).map_err(|_| WindowStoreError::Invalid)
}

async fn quota(
    tx: &mut Tx<'_>,
    access: &WindowAccess,
    exclude: Option<i64>,
    size: i64,
    limits: &WindowLimits,
) -> Result<()> {
    let (global_count, scope_count, global_bytes, scope_bytes): (i64, i64, i64, i64) =
        sqlx::query_as(
            "SELECT count(*), count(*) FILTER (WHERE scope_hash=$1 AND (NOT $3::boolean OR secret_hash IS NOT DISTINCT FROM $4)),
             coalesce(sum(stored_bytes),0)::bigint,
             coalesce(sum(stored_bytes) FILTER (WHERE scope_hash=$1 AND (NOT $3::boolean OR secret_hash IS NOT DISTINCT FROM $4)),0)::bigint
             FROM astral_calculation_windows WHERE ($2::bigint IS NULL OR id<>$2)
             ",
        )
        .bind(&access.scope_hash)
        .bind(exclude)
        .bind(access.quota_by_secret)
        .bind(&access.secret_hash)
        .fetch_one(&mut **tx)
        .await?;
    let exceeds = |count: i64, volume: i64, max_count: u64, max_bytes: u64| {
        count as u64 >= max_count || (volume as u64).saturating_add(size as u64) > max_bytes
    };
    if exceeds(
        scope_count,
        scope_bytes,
        limits.scope_count,
        limits.scope_bytes,
    ) {
        return Err(WindowStoreError::ScopeQuota);
    }
    if exceeds(
        global_count,
        global_bytes,
        limits.global_count,
        limits.global_bytes,
    ) {
        return Err(WindowStoreError::GlobalQuota);
    }
    Ok(())
}

async fn check_version(
    tx: &mut Tx<'_>,
    row: &mut Row,
    identity: &WindowIdentity,
    now: DateTime<Utc>,
    retention: Duration,
) -> Result<bool> {
    if row.state == "expired" || row.state == "invalidated" {
        return Ok(true);
    }
    if row.same_version(identity) {
        return Ok(true);
    }
    let purge = now
        .checked_add_signed(retention)
        .ok_or(WindowStoreError::Invalid)?;
    scrub(tx, row, "invalidated", now, purge).await?;
    Ok(false)
}

#[async_trait]
impl WindowStore for WindowRepository {
    async fn inspect(
        &self,
        access: &WindowAccess,
        now: DateTime<Utc>,
    ) -> Result<Option<WindowSnapshot>> {
        let mut tx = self.transaction().await?;
        let mut row = load(&mut tx, access, None).await?;
        if let Some(value) = &mut row {
            if !expire(&mut tx, value, now).await? {
                row = None;
            }
        }
        let snapshot = row.as_ref().map(Row::snapshot).transpose()?;
        tx.commit().await?;
        Ok(snapshot)
    }

    async fn reserve(
        &self,
        access: &WindowAccess,
        identity: &WindowIdentity,
        expected: Option<&WindowSnapshot>,
        limits: &WindowLimits,
        now: DateTime<Utc>,
        ttl: Duration,
        retention: Duration,
    ) -> Result<WindowReservation> {
        validate_identity(identity)?;
        let (expires, purge) = deadlines(now, ttl, retention)?;
        let mut tx = self.transaction().await?;
        if let Some(mut row) = load(&mut tx, access, expected.map(|s| s.id)).await? {
            if !expire(&mut tx, &mut row, now).await? {
                tx.commit().await?;
                return Err(WindowStoreError::Missing);
            }
            if expected.is_some_and(|snapshot| snapshot.id != row.id) {
                return Err(WindowStoreError::Missing);
            }
            if row.state == "expired" || row.state == "invalidated" {
                let error = if row.state == "expired" {
                    WindowStoreError::Expired
                } else {
                    WindowStoreError::VersionChanged
                };
                tx.commit().await?;
                return Err(error);
            }
            row.check_identity(identity)?;
            if !check_version(&mut tx, &mut row, identity, now, retention).await? {
                tx.commit().await?;
                return Err(WindowStoreError::VersionChanged);
            }
            let snapshot = row.snapshot()?;
            tx.commit().await?;
            return Ok(WindowReservation::Existing(snapshot));
        }
        if expected.is_some() {
            return Err(WindowStoreError::Missing);
        }
        let size = bytes(identity, None)?;
        quota(&mut tx, access, None, size, limits).await?;
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO astral_calculation_windows
             (scope_hash,key_hash,secret_hash,identity_hash,versions_json,provenance_json,state,
              stored_bytes,touched_at,expires_at,purge_at)
             VALUES ($1,$2,$3,$4,$5,$6,'received',$7,$8,$9,$10) RETURNING id",
        )
        .bind(&access.scope_hash)
        .bind(&access.key_hash)
        .bind(&access.secret_hash)
        .bind(&identity.identity_hash)
        .bind(&identity.versions)
        .bind(&identity.provenance)
        .bind(size)
        .bind(now)
        .bind(expires)
        .bind(purge)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(WindowReservation::Acquired(WindowSnapshot {
            id,
            cursor: 0,
            revision: 0,
            state: WindowState::Received,
            identity: Some(identity.clone()),
            aggregate: None,
            expires_at: expires,
        }))
    }

    async fn advance(
        &self,
        access: &WindowAccess,
        identity: &WindowIdentity,
        previous: &WindowSnapshot,
        advance: &WindowAdvance,
        limits: &WindowLimits,
        now: DateTime<Utc>,
        ttl: Duration,
        retention: Duration,
    ) -> Result<WindowSnapshot> {
        validate_identity(identity)?;
        let (expires, purge) = deadlines(now, ttl, retention)?;
        let mut tx = self.transaction().await?;
        let mut row = match generation(&mut tx, access, previous, now).await {
            Ok(row) => row,
            Err(error) => {
                tx.commit().await?;
                return Err(error);
            }
        };
        row.check_identity(identity)?;
        if !check_version(&mut tx, &mut row, identity, now, retention).await? {
            tx.commit().await?;
            return Err(WindowStoreError::VersionChanged);
        }
        if row.revision != previous.revision
            || row.cursor != previous.cursor
            || row.state == "completed"
            || row.state == "expired"
            || row.state == "invalidated"
        {
            let snapshot = row.snapshot()?;
            tx.commit().await?;
            return Ok(snapshot);
        }
        if advance.cursor <= row.cursor || !advance.aggregate.is_object() {
            return Err(WindowStoreError::Invalid);
        }
        let size = bytes(identity, Some(&advance.aggregate))?;
        quota(&mut tx, access, Some(row.id), size, limits).await?;
        let state = if advance.completed {
            "completed"
        } else {
            "running"
        };
        sqlx::query(
            "UPDATE astral_calculation_windows SET cursor=$2, revision=revision+1, state=$3,
             aggregate_json=$4, stored_bytes=$5, touched_at=$6, expires_at=$7, purge_at=$8
             WHERE id=$1",
        )
        .bind(row.id)
        .bind(advance.cursor)
        .bind(state)
        .bind(&advance.aggregate)
        .bind(size)
        .bind(now)
        .bind(expires)
        .bind(purge)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(WindowSnapshot {
            id: row.id,
            cursor: advance.cursor,
            revision: row.revision + 1,
            state: if advance.completed {
                WindowState::Completed
            } else {
                WindowState::Running
            },
            identity: Some(identity.clone()),
            aggregate: Some(advance.aggregate.clone()),
            expires_at: expires,
        })
    }

    async fn invalidate(
        &self,
        access: &WindowAccess,
        identity: &WindowIdentity,
        previous: &WindowSnapshot,
        now: DateTime<Utc>,
        retention: Duration,
    ) -> Result<WindowSnapshot> {
        validate_identity(identity)?;
        let purge = now
            .checked_add_signed(retention)
            .ok_or(WindowStoreError::Invalid)?;
        if retention <= Duration::zero() {
            return Err(WindowStoreError::Invalid);
        }
        let mut tx = self.transaction().await?;
        let mut row = match generation(&mut tx, access, previous, now).await {
            Ok(row) => row,
            Err(error) => {
                tx.commit().await?;
                return Err(error);
            }
        };
        row.check_identity(identity)?;
        if !check_version(&mut tx, &mut row, identity, now, retention).await? {
            tx.commit().await?;
            return Err(WindowStoreError::VersionChanged);
        }
        if row.state != "expired" && row.state != "invalidated" {
            scrub(&mut tx, &mut row, "invalidated", now, purge).await?;
        }
        let snapshot = row.snapshot()?;
        tx.commit().await?;
        Ok(snapshot)
    }

    async fn maintain(&self, now: DateTime<Utc>, retention: Duration, limit: u32) -> Result<u64> {
        if retention <= Duration::zero() || limit == 0 {
            return Err(WindowStoreError::Invalid);
        }
        let mut tx = self.transaction().await?;
        let ids: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM astral_calculation_windows
             WHERE purge_at <= $1 OR (expires_at <= $1 AND state NOT IN ('expired','invalidated'))
             ORDER BY expires_at, id LIMIT $2 FOR UPDATE",
        )
        .bind(now)
        .bind(i64::from(limit))
        .fetch_all(&mut *tx)
        .await?;
        for id in &ids {
            sqlx::query("DELETE FROM astral_calculation_windows WHERE id=$1 AND purge_at <= $2")
                .bind(id)
                .bind(now)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "UPDATE astral_calculation_windows SET state='expired', cursor=0,
                 revision=revision+1, versions_json=NULL, provenance_json=NULL,
                 aggregate_json=NULL, stored_bytes=0, touched_at=expires_at
                 WHERE id=$1 AND expires_at <= $2 AND state NOT IN ('expired','invalidated')",
            )
            .bind(id)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(ids.len() as u64)
    }
}
