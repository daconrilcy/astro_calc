//! Composition of the resumable calculation service.

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::PgPool;
use tokio::sync::Semaphore;

use crate::application::chart_context::prepare_birth_candidate;
use crate::application::ports::SimplifiedCatalogStore;
use crate::application::ports::{CandidateFactProvenance, WindowPreparationError};
use crate::application::window_calculation::{
    WindowCalculation, WindowCalculationService, WindowPolicy, WindowPreparation, WindowPrepared,
    WindowProduct,
};
use crate::astrology::ephemeris::EphemerisEngine;
use crate::astrology::uncertainty::{WindowAccumulator, WindowSummary};
use crate::domain::{CalculationProfileSnapshot, ChartObject};
use crate::domain::{CandidateBirth, CandidateRequest, RuntimeOptions};
use crate::features::natal::application::natal_calculation_service::PreparedCalculationWindow;
use crate::features::natal::application::NatalCalculationService;
use crate::features::simplified::AstroSimplifiedNatalRequest;
use crate::infra::db::calculation_repository::CalculationRepository;
use crate::infra::db::catalog_repository::CatalogRepository;
use crate::infra::db::reference_repository::ReferenceRepository;
use crate::infra::db::simplified_catalog_repository::SimplifiedCatalogRepository;
use crate::infra::db::window_repository::WindowRepository;
use crate::shared::error::RuntimeError;
use crate::shared::time::UtcSecondWindow;

pub struct RuntimeWindowPreparation<E> {
    natal:
        NatalCalculationService<CalculationRepository, CatalogRepository, ReferenceRepository, E>,
    references: ReferenceRepository,
    simplified: SimplifiedCatalogRepository,
    resolution_capacity: Arc<Semaphore>,
    resolution: ResolutionControl,
}

#[derive(Default, Clone)]
struct ResolutionControl {
    #[cfg(feature = "test-utils")]
    before_resolve: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl ResolutionControl {
    fn before_resolve(&self) {
        #[cfg(feature = "test-utils")]
        if let Some(before_resolve) = &self.before_resolve {
            before_resolve();
        }
    }
}

struct RuntimeCalculation(PreparedCalculationWindow);

impl WindowCalculation for RuntimeCalculation {
    fn window(&self) -> &UtcSecondWindow {
        self.0.window()
    }
    fn profile(&self) -> &CalculationProfileSnapshot {
        self.0.profile()
    }
    fn objects(&self) -> &[ChartObject] {
        self.0.objects()
    }
    fn source_provenance(
        &self,
        engine: &dyn EphemerisEngine,
    ) -> Result<Vec<CandidateFactProvenance>, RuntimeError> {
        self.0.source_provenance(engine)
    }
    fn observe_second(
        &self,
        engine: &dyn EphemerisEngine,
        cursor: u64,
        accumulator: &mut WindowAccumulator,
    ) -> Result<(), RuntimeError> {
        self.0.observe_second(engine, cursor, accumulator)
    }
    fn present_simplified(
        &self,
        summary: &WindowSummary,
        orb: f64,
    ) -> Result<serde_json::Value, RuntimeError> {
        AstroSimplifiedNatalRequest::present_window_signs(
            summary,
            self.0.profile(),
            self.0.objects(),
            orb,
        )
    }
}

#[async_trait]
impl<E: EphemerisEngine + Send + Sync + 'static> WindowPreparation for RuntimeWindowPreparation<E> {
    async fn prepare(
        &self,
        request: &CandidateRequest<CandidateBirth>,
        product: WindowProduct,
        persisted_window: Option<crate::shared::time::UtcSecondWindow>,
    ) -> Result<WindowPrepared, WindowPreparationError> {
        let prepared = prepare_birth_candidate(&self.references, request).await?;
        let precision = &prepared.precision;
        let window = match persisted_window {
            Some(window) => window,
            None => {
                let permit = self
                    .resolution_capacity
                    .clone()
                    .try_acquire_owned()
                    .map_err(|_| WindowPreparationError::Saturated)?;
                let precision = precision.clone();
                let civil = request.input.precision.clone();
                let limit = prepared.profile.profile.max_civil_window_seconds;
                let control = self.resolution.clone();
                tokio::task::spawn_blocking(move || {
                    let _permit = permit;
                    control.before_resolve();
                    crate::shared::time::resolve_prepared_window(
                        precision.exact_utc,
                        precision.civil_window.as_ref(),
                        precision.timezone.as_deref(),
                        &civil,
                        limit,
                    )
                    .map_err(RuntimeError::InvalidEngineRequest)
                })
                .await
                .map_err(|_| WindowPreparationError::TaskFailed)??
            }
        };
        let cusp_warning_orb_deg = if product == WindowProduct::Simplified {
            let catalog = self.simplified.simplified_catalog().await?;
            let exclusions = self.simplified.profile_feature_exclusions().await?;
            let mut scopes = catalog.calculation_scopes.iter().filter(|scope| {
                scope.supports_object_sign_facts
                    && scope.supports_ambiguous_facts
                    && !scope.supports_angles
                    && !scope.supports_houses
            });
            let scope = scopes
                .next()
                .filter(|_| scopes.next().is_none())
                .ok_or_else(|| {
                    RuntimeError::InvalidRuntimeTable("ambiguous simplified window scope".into())
                })?;
            if crate::features::simplified::SimplifiedCatalog::profile_feature_exclusions_for(
                &exclusions,
                "natal_simplified",
                &scope.code,
            )
            .is_empty()
            {
                return Err(RuntimeError::InvalidRuntimeTable(
                    "missing simplified profile exclusions".into(),
                )
                .into());
            }
            Some(catalog.policy.cusp_warning_orb_deg)
        } else {
            None
        };
        let calculation = self.natal.prepare_window(prepared, window, "basic").await?;
        Ok(WindowPrepared {
            calculation: Box::new(RuntimeCalculation(calculation)),
            cusp_warning_orb_deg,
        })
    }
}

pub type WindowService<E> =
    WindowCalculationService<RuntimeWindowPreparation<E>, E, WindowRepository>;

pub fn build_window_service<E>(
    pool: PgPool,
    ephemeris: E,
    options: RuntimeOptions,
    policy: WindowPolicy,
) -> WindowService<E>
where
    E: EphemerisEngine + Send + Sync + 'static,
{
    build_with_resolution(
        pool,
        ephemeris,
        options,
        policy,
        ResolutionControl::default(),
    )
}

#[cfg(feature = "test-utils")]
pub fn build_window_service_with_resolution_hook<E>(
    pool: PgPool,
    ephemeris: E,
    options: RuntimeOptions,
    policy: WindowPolicy,
    before_resolve: Arc<dyn Fn() + Send + Sync>,
) -> WindowService<E>
where
    E: EphemerisEngine + Send + Sync + 'static,
{
    build_with_resolution(
        pool,
        ephemeris,
        options,
        policy,
        ResolutionControl {
            before_resolve: Some(before_resolve),
        },
    )
}

fn build_with_resolution<E>(
    pool: PgPool,
    ephemeris: E,
    options: RuntimeOptions,
    policy: WindowPolicy,
    resolution: ResolutionControl,
) -> WindowService<E>
where
    E: EphemerisEngine + Send + Sync + 'static,
{
    let engine = Arc::new(ephemeris);
    let references = ReferenceRepository::new(pool.clone());
    let natal = NatalCalculationService::new(
        CalculationRepository::new(pool.clone()),
        CatalogRepository::new(pool.clone()),
        references.clone(),
        engine.clone(),
        options.clone(),
    );
    let preparation = RuntimeWindowPreparation {
        natal,
        references,
        simplified: SimplifiedCatalogRepository::new(pool.clone()),
        resolution_capacity: Arc::new(Semaphore::new(policy.max_native)),
        resolution,
    };
    WindowCalculationService::new(
        preparation,
        engine,
        WindowRepository::new(pool),
        options,
        policy,
    )
}
