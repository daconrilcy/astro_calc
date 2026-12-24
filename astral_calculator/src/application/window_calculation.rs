//! Durable, bounded calculation of a complete UTC uncertainty window.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::application::ports::{
    WindowAccess, WindowAdvance, WindowIdentity, WindowReservation, WindowSnapshot, WindowState,
    WindowStore,
};
use crate::astrology::ephemeris::EphemerisEngine;
use crate::domain::{CandidateBirth, CandidateRequest, RuntimeOptions};
use crate::shared::error::RuntimeError;
use crate::shared::time::UtcSecondWindow;

mod progress;
use progress::{
    check_state, classify_preparation, classify_runtime, observe_block, render_complete,
    restore_progress, validate_window_input,
};

pub use crate::application::ports::{
    WindowError, WindowInvalidCause, WindowPolicy, WindowProduct, WindowResponse,
};

pub use crate::application::ports::{WindowCalculation, WindowPreparation, WindowPrepared};

struct Cancellation(Arc<AtomicBool>);

struct WindowRun {
    request: CandidateRequest<CandidateBirth>,
    access: WindowAccess,
    product: WindowProduct,
    prepared: Arc<WindowPrepared>,
    window: UtcSecondWindow,
    identity: WindowIdentity,
    snapshot: WindowSnapshot,
    cancelled: Arc<AtomicBool>,
    deadline: Instant,
}

impl Drop for Cancellation {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

pub struct WindowCalculationService<N, E, W> {
    preparation: N,
    engine: Arc<E>,
    store: Arc<W>,
    options: RuntimeOptions,
    policy: WindowPolicy,
    /// Global admission budget shared by window and exact calculations.
    pub capacity: Arc<Semaphore>,
    scopes: Mutex<HashMap<String, Weak<Semaphore>>>,
    closed: Arc<AtomicBool>,
    clock: Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>,
    maintenance_stop: tokio::sync::watch::Sender<bool>,
    maintenance_started: AtomicBool,
}

impl<N, E, W> WindowCalculationService<N, E, W>
where
    N: WindowPreparation,
    E: EphemerisEngine + Send + Sync + 'static,
    W: WindowStore + 'static,
{
    pub fn new(
        preparation: N,
        engine: Arc<E>,
        store: W,
        options: RuntimeOptions,
        policy: WindowPolicy,
    ) -> Self {
        Self {
            preparation,
            engine,
            store: Arc::new(store),
            options,
            policy,
            capacity: Arc::new(Semaphore::new(policy.max_native)),
            scopes: Mutex::new(HashMap::new()),
            closed: Arc::new(AtomicBool::new(false)),
            clock: Arc::new(Utc::now),
            maintenance_stop: tokio::sync::watch::channel(false).0,
            maintenance_started: AtomicBool::new(false),
        }
    }

    pub fn with_clock(mut self, clock: impl Fn() -> DateTime<Utc> + Send + Sync + 'static) -> Self {
        self.clock = Arc::new(clock);
        self
    }

    /// Stop new admission. Already running native work retains its permit until it exits.
    pub fn shutdown(&self) {
        self.closed.store(true, Ordering::Release);
        self.capacity.close();
        let _ = self.maintenance_stop.send(true);
    }

    pub async fn maintain_once(&self) -> Result<u64, WindowError> {
        Ok(self
            .store
            .maintain((self.clock)(), self.policy.retention, 32)
            .await?)
    }

    /// Run bounded cleanup independently of requests and ephemeris availability.
    pub fn start_maintenance(&self) {
        self.start_maintenance_with_interval(Duration::from_secs(60));
    }

    pub fn start_maintenance_with_interval(&self, interval: Duration) {
        if interval.is_zero() {
            return;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        if self.maintenance_started.swap(true, Ordering::AcqRel) {
            return;
        }
        let mut stop = self.maintenance_stop.subscribe();
        let store = self.store.clone();
        let clock = self.clock.clone();
        let retention = self.policy.retention;
        runtime.spawn(async move {
            let mut tick = tokio::time::interval(interval);
            loop {
                if *stop.borrow() {
                    break;
                }
                tokio::select! {
                    biased;
                    changed = stop.changed() => {
                        if changed.is_err() || *stop.borrow() { break; }
                    }
                    _ = tick.tick() => {
                        tokio::select! {
                            biased;
                            _ = stop.changed() => break,
                            _ = store.maintain(clock(), retention, 32) => {}
                        }
                    }
                }
            }
        });
    }

    pub async fn calculate(
        &self,
        request: CandidateRequest<CandidateBirth>,
        access: WindowAccess,
        resume: bool,
        product: WindowProduct,
    ) -> Result<WindowResponse, WindowError> {
        self.calculate_bound(request, access, resume, product, None)
            .await
    }

    /// Bind transport-level projection choices to the durable request identity.
    pub async fn calculate_bound(
        &self,
        request: CandidateRequest<CandidateBirth>,
        access: WindowAccess,
        resume: bool,
        product: WindowProduct,
        binding: Option<&str>,
    ) -> Result<WindowResponse, WindowError> {
        if access.scope_hash.is_empty()
            || access.key_hash.is_empty()
            || access.secret_hash.as_deref().is_none_or(str::is_empty)
        {
            return Err(WindowError::Unauthorized);
        }
        if self.policy.max_native == 0
            || self.policy.max_native_per_scope == 0
            || !(1..=900).contains(&self.policy.max_block_seconds)
            || self.policy.timeout.is_zero()
            || self.policy.ttl <= chrono::Duration::zero()
            || self.policy.retention <= chrono::Duration::zero()
        {
            return Err(WindowError::Unavailable);
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        let _guard = Cancellation(cancelled.clone());
        let deadline = Instant::now() + self.policy.timeout;
        let request_hash = match binding {
            Some(binding) => hash_json(&(hash_json(&(&request, product))?, binding))?,
            None => hash_json(&(&request, product))?,
        };
        let request = (request, request_hash);
        let calculation =
            self.calculate_inner(request, access, resume, product, cancelled, deadline);
        tokio::time::timeout(self.policy.timeout, calculation)
            .await
            .map_err(|_| WindowError::Timeout)?
    }

    async fn calculate_inner(
        &self,
        (request, request_hash): (CandidateRequest<CandidateBirth>, String),
        access: WindowAccess,
        resume: bool,
        product: WindowProduct,
        cancelled: Arc<AtomicBool>,
        deadline: Instant,
    ) -> Result<WindowResponse, WindowError> {
        let previous = self.store.inspect(&access, (self.clock)()).await?;
        validate_window_input(&request)?;
        if let Some(snapshot) = previous.as_ref() {
            check_state(snapshot)?;
            if snapshot
                .identity
                .as_ref()
                .is_some_and(|i| i.identity_hash != request_hash)
            {
                return Err(WindowError::Conflict);
            }
        }
        if previous.is_none() && resume {
            return Err(WindowError::NotFound);
        }
        if let Some(snapshot) = previous.as_ref() {
            let identity = snapshot.identity.as_ref().ok_or_else(invariant)?;
            let fixed = self.fixed_versions(product);
            if fixed.as_object().is_some_and(|fields| {
                fields
                    .iter()
                    .any(|(key, value)| identity.versions.get(key) != Some(value))
            }) {
                self.invalidate_if_present(&access, Some(snapshot)).await?;
                return Err(WindowError::VersionChanged);
            }
        }
        let persisted_window = previous
            .as_ref()
            .and_then(|snapshot| {
                let identity = snapshot.identity.as_ref()?;
                if identity.identity_hash != request_hash {
                    return None;
                }
                snapshot.aggregate.as_ref()?.get("window").cloned()
            })
            .map(serde_json::from_value::<UtcSecondWindow>)
            .transpose()
            .map_err(|_| invariant())?;
        let prepared = self
            .preparation
            .prepare(&request, product, persisted_window)
            .await
            .map_err(classify_preparation)?;
        let window = prepared.calculation.window().clone();
        let versions = self.versions(&prepared, product);
        if let Some(snapshot) = previous.as_ref() {
            self.check_existing(&access, snapshot, &request_hash, &versions)
                .await?;
        } else if resume {
            return Err(WindowError::NotFound);
        }
        if self.closed.load(Ordering::Acquire) {
            return Err(WindowError::Closed);
        }
        let prepared = Arc::new(prepared);
        let provenance = match self.probe(prepared.clone(), &access.quota_scope()).await? {
            Ok(value) => value,
            Err(error) => {
                self.invalidate_if_present(&access, previous.as_ref())
                    .await?;
                return Err(if previous.is_some() {
                    WindowError::SourceUnavailable
                } else {
                    classify_runtime(error)
                });
            }
        };
        if self.closed.load(Ordering::Acquire) {
            return Err(WindowError::Closed);
        }
        let identity = WindowIdentity {
            identity_hash: request_hash,
            versions,
            provenance,
        };
        self.store
            .maintain((self.clock)(), self.policy.retention, 32)
            .await?;
        let reservation = self
            .store
            .reserve(
                &access,
                &identity,
                previous.as_ref(),
                &self.policy.limits,
                (self.clock)(),
                self.policy.ttl,
                self.policy.retention,
            )
            .await?;
        let snapshot = match reservation {
            WindowReservation::Acquired(s) | WindowReservation::Existing(s) => s,
        };
        self.finish_or_advance(WindowRun {
            request,
            access,
            product,
            prepared,
            window,
            identity,
            snapshot,
            cancelled,
            deadline,
        })
        .await
    }

    fn fixed_versions(&self, product: WindowProduct) -> Value {
        json!({
            "engine": self.options.engine_version,
            "ephemeris": self.options.ephemeris_version,
            "time_model": "swiss_utc_to_jd_tt_ut1",
            "tzdb": chrono_tz::IANA_TZDB_VERSION,
            "aggregation": "utc_second_window_v2",
            "product": product,
        })
    }

    fn versions(&self, prepared: &WindowPrepared, product: WindowProduct) -> Value {
        let profile = prepared.calculation.profile();
        let mut versions = self.fixed_versions(product);
        let profile_versions = json!({
            "profile": profile.profile.id,
            "reference": profile.profile.reference_version_id,
            "profile_version": profile.version,
            "cusp_warning_orb_deg": prepared.cusp_warning_orb_deg,
        });
        if let (Some(target), Some(fields)) =
            (versions.as_object_mut(), profile_versions.as_object())
        {
            target.extend(fields.clone());
        }
        versions
    }

    async fn check_existing(
        &self,
        access: &WindowAccess,
        snapshot: &WindowSnapshot,
        request_hash: &str,
        versions: &Value,
    ) -> Result<(), WindowError> {
        check_state(snapshot)?;
        let identity = snapshot.identity.as_ref().ok_or_else(invariant)?;
        if identity.identity_hash != request_hash {
            return Err(WindowError::Conflict);
        }
        if &identity.versions != versions {
            self.store
                .invalidate(
                    access,
                    identity,
                    snapshot,
                    (self.clock)(),
                    self.policy.retention,
                )
                .await?;
            return Err(WindowError::VersionChanged);
        }
        Ok(())
    }

    async fn invalidate_if_present(
        &self,
        access: &WindowAccess,
        snapshot: Option<&WindowSnapshot>,
    ) -> Result<(), WindowError> {
        if let Some(snapshot) = snapshot {
            if let Some(identity) = snapshot.identity.as_ref() {
                self.store
                    .invalidate(
                        access,
                        identity,
                        snapshot,
                        (self.clock)(),
                        self.policy.retention,
                    )
                    .await?;
            }
        }
        Ok(())
    }

    pub fn acquire(
        &self,
        scope: &str,
    ) -> Result<(OwnedSemaphorePermit, OwnedSemaphorePermit), WindowError> {
        if self.closed.load(Ordering::Acquire) {
            return Err(WindowError::Closed);
        }
        let semaphore = {
            let mut scopes = self.scopes.lock().map_err(|_| WindowError::Unavailable)?;
            scopes.retain(|_, weak| weak.strong_count() > 0);
            scopes
                .get(scope)
                .and_then(Weak::upgrade)
                .unwrap_or_else(|| {
                    let semaphore = Arc::new(Semaphore::new(self.policy.max_native_per_scope));
                    scopes.insert(scope.to_owned(), Arc::downgrade(&semaphore));
                    semaphore
                })
        };
        let local = semaphore
            .try_acquire_owned()
            .map_err(|_| WindowError::Quota)?;
        let global = self
            .capacity
            .clone()
            .try_acquire_owned()
            .map_err(|_| WindowError::GlobalQuota)?;
        Ok((global, local))
    }

    async fn probe(
        &self,
        prepared: Arc<WindowPrepared>,
        scope: &str,
    ) -> Result<Result<Value, RuntimeError>, WindowError> {
        let permit = self.acquire(scope)?;
        let engine = self.engine.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let sources = prepared.calculation.source_provenance(engine.as_ref())?;
            // Civil input is already bound by the request hash.
            let sources: Vec<_> = sources
                .iter()
                .map(|source| {
                    json!({
                        "time_model": source.time_model,
                        "tzdb": source.tzdb_version,
                        "jd_tt": source.jd_tt,
                        "jd_ut1": source.jd_ut1,
                        "sources": source.sources,
                    })
                })
                .collect();
            Ok(json!({ "segments": sources }))
        })
        .await
        .map_err(|_| WindowError::Unavailable)
    }

    async fn finish_or_advance(&self, run: WindowRun) -> Result<WindowResponse, WindowError> {
        let WindowRun {
            request,
            access,
            product,
            prepared,
            window,
            identity,
            snapshot,
            cancelled,
            deadline,
        } = run;
        check_state(&snapshot)?;
        let progress = restore_progress(
            &snapshot,
            &window,
            &prepared,
            request.input.location.is_some(),
        )?;
        if snapshot.state == WindowState::Completed {
            return render_complete(progress, &prepared, &request, product, &identity);
        }
        let permit = self.acquire(&access.quota_scope())?;
        let engine = self.engine.clone();
        let block_deadline = Instant::now() + self.policy.timeout / 4;
        let max_block_seconds = self.policy.max_block_seconds;
        let closed = self.closed.clone();
        if closed.load(Ordering::Acquire) {
            return Err(WindowError::Closed);
        }
        let calculation = prepared.clone();
        let progress = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            observe_block(
                progress,
                &calculation,
                engine.as_ref(),
                &cancelled,
                &closed,
                deadline,
                block_deadline,
                max_block_seconds,
            )
        })
        .await
        .map_err(|_| WindowError::Unavailable)?;
        let progress = match progress {
            Ok(progress) => progress,
            Err(WindowError::SourceUnavailable) => {
                self.invalidate_if_present(&access, Some(&snapshot)).await?;
                return Err(WindowError::SourceUnavailable);
            }
            Err(error) => return Err(error),
        };

        // Re-read the effective references and source content before committing any block.
        let fresh = self
            .preparation
            .prepare(&request, product, Some(window.clone()))
            .await
            .map_err(classify_preparation)?;
        if self.versions(&fresh, product) != identity.versions {
            self.invalidate_if_present(&access, Some(&snapshot)).await?;
            return Err(WindowError::VersionChanged);
        }
        let fresh = Arc::new(fresh);
        let provenance = match self.probe(fresh.clone(), &access.quota_scope()).await? {
            Ok(value) => value,
            Err(_) => {
                self.invalidate_if_present(&access, Some(&snapshot)).await?;
                return Err(WindowError::SourceUnavailable);
            }
        };
        if self.closed.load(Ordering::Acquire) {
            return Err(WindowError::Closed);
        }
        if provenance != identity.provenance {
            self.invalidate_if_present(&access, Some(&snapshot)).await?;
            return Err(WindowError::VersionChanged);
        }
        let cursor = progress.accumulator.observed_seconds();
        let complete = cursor == progress.window.total_seconds();
        let advance = WindowAdvance {
            cursor: i64::try_from(cursor).map_err(|_| invariant())?,
            aggregate: serde_json::to_value(&progress)
                .map_err(|e| WindowError::Internal(e.into()))?,
            completed: complete,
        };
        let committed = self
            .store
            .advance(
                &access,
                &identity,
                &snapshot,
                &advance,
                &self.policy.limits,
                (self.clock)(),
                self.policy.ttl,
                self.policy.retention,
            )
            .await?;
        check_state(&committed)?;
        let progress = restore_progress(
            &committed,
            &window,
            &fresh,
            request.input.location.is_some(),
        )?;
        if committed.state == WindowState::Completed {
            render_complete(progress, &fresh, &request, product, &identity)
        } else {
            Ok(WindowResponse::Progress {
                cursor: progress.accumulator.observed_seconds(),
                total: progress.window.total_seconds(),
                resume: true,
            })
        }
    }
}

/// Hash credentials before passing them to storage. Domain separation prevents reuse
/// of the same credential as a different kind of identifier.
pub fn hash_window_credential(namespace: &str, value: &str) -> String {
    let mut digest = Sha256::new();
    digest.update((namespace.len() as u64).to_be_bytes());
    digest.update(namespace.as_bytes());
    digest.update(value.as_bytes());
    hex::encode(digest.finalize())
}

fn hash_json(value: &impl Serialize) -> Result<String, WindowError> {
    let bytes = serde_json::to_vec(value).map_err(|e| WindowError::Internal(e.into()))?;
    Ok(hex::encode(Sha256::digest(bytes)))
}

fn invariant() -> WindowError {
    WindowError::Internal(RuntimeError::InvalidRuntimeTable(
        "invalid window progress".into(),
    ))
}
