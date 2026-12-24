use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::shared::error::RuntimeError;

#[derive(Debug, Clone)]
pub struct WindowAccess {
    pub scope_hash: String,
    pub quota_by_secret: bool,
    pub key_hash: String,
    pub secret_hash: Option<String>,
}

impl WindowAccess {
    pub fn quota_scope(&self) -> String {
        if self.quota_by_secret {
            format!(
                "{}:{}",
                self.scope_hash,
                self.secret_hash.as_deref().unwrap_or_default()
            )
        } else {
            self.scope_hash.clone()
        }
    }
}

#[derive(Debug, Clone)]
pub struct WindowIdentity {
    pub identity_hash: String,
    pub versions: Value,
    pub provenance: Value,
}

#[derive(Debug, Clone, Copy)]
pub struct WindowLimits {
    /// Stored rows, including expiration markers. Native execution has a separate limit.
    pub scope_count: u64,
    pub global_count: u64,
    /// Serialized versions, provenance and aggregate bytes, excluding database overhead.
    pub scope_bytes: u64,
    pub global_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowState {
    Received,
    Running,
    Completed,
    Invalidated,
    Expired,
}

#[derive(Debug, Clone)]
pub struct WindowSnapshot {
    pub id: i64,
    pub cursor: i64,
    pub revision: i64,
    pub state: WindowState,
    pub identity: Option<WindowIdentity>,
    pub aggregate: Option<Value>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct WindowAdvance {
    pub cursor: i64,
    pub aggregate: Value,
    pub completed: bool,
}

#[derive(Debug, Clone)]
pub enum WindowReservation {
    Acquired(WindowSnapshot),
    Existing(WindowSnapshot),
}

#[derive(Debug, thiserror::Error)]
pub enum WindowStoreError {
    #[error("window access denied")]
    Unauthorized,
    #[error("window identity conflict")]
    Conflict,
    #[error("window generation no longer exists")]
    Missing,
    #[error("window expired")]
    Expired,
    #[error("window version changed")]
    VersionChanged,
    #[error("requester window quota exceeded")]
    ScopeQuota,
    #[error("global window quota exceeded")]
    GlobalQuota,
    #[error("invalid window operation")]
    Invalid,
    #[error(transparent)]
    Backend(#[from] RuntimeError),
}

#[async_trait]
pub trait WindowStore: Send + Sync {
    async fn inspect(
        &self,
        access: &WindowAccess,
        now: DateTime<Utc>,
    ) -> Result<Option<WindowSnapshot>, WindowStoreError>;
    async fn reserve(
        &self,
        access: &WindowAccess,
        identity: &WindowIdentity,
        expected: Option<&WindowSnapshot>,
        limits: &WindowLimits,
        now: DateTime<Utc>,
        ttl: Duration,
        retention: Duration,
    ) -> Result<WindowReservation, WindowStoreError>;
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
    ) -> Result<WindowSnapshot, WindowStoreError>;
    async fn invalidate(
        &self,
        access: &WindowAccess,
        identity: &WindowIdentity,
        previous: &WindowSnapshot,
        now: DateTime<Utc>,
        retention: Duration,
    ) -> Result<WindowSnapshot, WindowStoreError>;
    async fn maintain(
        &self,
        now: DateTime<Utc>,
        retention: Duration,
        limit: u32,
    ) -> Result<u64, WindowStoreError>;
}

use crate::astrology::ephemeris::EphemerisEngine;
use crate::astrology::uncertainty::{WindowAccumulator, WindowSummary};
use crate::domain::{CalculationProfileSnapshot, CandidateBirth, CandidateRequest, ChartObject};
use crate::shared::time::UtcSecondWindow;

pub struct WindowPrepared {
    pub calculation: Box<dyn WindowCalculation>,
    pub cusp_warning_orb_deg: Option<f64>,
}

pub trait WindowCalculation: Send + Sync {
    fn window(&self) -> &UtcSecondWindow;
    fn profile(&self) -> &CalculationProfileSnapshot;
    fn objects(&self) -> &[ChartObject];
    fn source_provenance(
        &self,
        engine: &dyn EphemerisEngine,
    ) -> Result<Vec<super::CandidateFactProvenance>, RuntimeError>;
    fn observe_second(
        &self,
        engine: &dyn EphemerisEngine,
        cursor: u64,
        accumulator: &mut WindowAccumulator,
    ) -> Result<(), RuntimeError>;
    fn present_simplified(&self, summary: &WindowSummary, orb: f64) -> Result<Value, RuntimeError>;
}

#[async_trait]
pub trait WindowPreparation: Send + Sync {
    async fn prepare(
        &self,
        request: &CandidateRequest<CandidateBirth>,
        product: WindowProduct,
        persisted_window: Option<UtcSecondWindow>,
    ) -> Result<WindowPrepared, WindowPreparationError>;
}

#[derive(Debug, thiserror::Error)]
pub enum WindowPreparationError {
    #[error(transparent)]
    Runtime(#[from] RuntimeError),
    #[error("civil resolution capacity exhausted")]
    Saturated,
    #[error("civil resolution task failed")]
    TaskFailed,
}

#[derive(Debug, Clone, Copy)]
pub struct WindowPolicy {
    pub limits: WindowLimits,
    pub timeout: std::time::Duration,
    pub ttl: chrono::Duration,
    pub retention: chrono::Duration,
    pub max_native: usize,
    pub max_native_per_scope: usize,
    pub max_block_seconds: u64,
}

impl Default for WindowPolicy {
    fn default() -> Self {
        Self {
            limits: WindowLimits {
                scope_count: 16,
                global_count: 256,
                scope_bytes: 64 * 1024 * 1024,
                global_bytes: 1024 * 1024 * 1024,
            },
            timeout: std::time::Duration::from_secs(30),
            ttl: chrono::Duration::hours(24),
            retention: chrono::Duration::hours(24),
            max_native: 4,
            max_native_per_scope: 1,
            max_block_seconds: 900,
        }
    }
}

impl WindowPolicy {
    pub fn with_retention_seconds(mut self, ttl: i64, retention: i64) -> Self {
        self.ttl = chrono::Duration::try_seconds(ttl).unwrap_or(chrono::Duration::zero());
        self.retention =
            chrono::Duration::try_seconds(retention).unwrap_or(chrono::Duration::zero());
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowProduct {
    Natal,
    Simplified,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum WindowResponse {
    Progress {
        cursor: u64,
        total: u64,
        resume: bool,
    },
    Complete {
        result: Value,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum WindowError {
    #[error("window access denied")]
    Unauthorized,
    #[error("window access forbidden")]
    Forbidden,
    #[error("idempotency key already used for a different request")]
    Conflict,
    #[error("window version changed; submit a new request")]
    VersionChanged,
    #[error("window expired; submit a new request")]
    Expired,
    #[error("window not found")]
    NotFound,
    #[error("window quota exceeded")]
    Quota,
    #[error("global window quota exceeded")]
    GlobalQuota,
    #[error("window dependency unavailable")]
    Unavailable,
    #[error("window deadline exceeded")]
    Timeout,
    #[error("window admission closed")]
    Closed,
    #[error("invalid window request")]
    Invalid(WindowInvalidCause),
    #[error("ephemeris source unavailable")]
    SourceUnavailable,
    #[error("reference data unavailable")]
    ReferencesUnavailable,
    #[error("window preparation task unavailable")]
    TaskUnavailable,
    #[error("window calculation failed")]
    Internal(RuntimeError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowInvalidCause {
    Selection,
    Timezone,
    Interval,
    System,
    Location,
    Geometry,
    Coverage,
}

impl From<WindowStoreError> for WindowError {
    fn from(error: WindowStoreError) -> Self {
        match error {
            WindowStoreError::Unauthorized => Self::Forbidden,
            WindowStoreError::Conflict => Self::Conflict,
            WindowStoreError::Missing => Self::NotFound,
            WindowStoreError::Expired => Self::Expired,
            WindowStoreError::VersionChanged => Self::VersionChanged,
            WindowStoreError::ScopeQuota => Self::Quota,
            WindowStoreError::GlobalQuota => Self::GlobalQuota,
            WindowStoreError::Invalid => Self::Internal(RuntimeError::InvalidRuntimeTable(
                "invalid window storage operation".into(),
            )),
            WindowStoreError::Backend(_) => Self::Unavailable,
        }
    }
}
