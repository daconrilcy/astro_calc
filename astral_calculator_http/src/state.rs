//! Contient l'etat partage du serveur HTTP utilise par Axum.
//! Le state regroupe la configuration, le pool PostgreSQL, le runtime et le
//! registre de schemas pour les handlers.

use std::sync::Arc;

use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
use astral_calculator::runtime::ChartCalculationRuntimeService;
use sqlx::PgPool;

use crate::config::AppConfig;
use crate::schema_registry::SchemaRegistry;

/// Etat partage entre tous les handlers HTTP.
#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub pool: PgPool,
    pub service: Arc<ChartCalculationRuntimeService<SwissEphemerisEngine>>,
    pub schema_registry: Arc<SchemaRegistry>,
}

use astral_calculator::application::window_calculation::WindowCalculationService;

/// État du routeur de fenêtres, séparé du serveur historique.
pub struct WindowHttpState<N, E, W> {
    pub config: AppConfig,
    pub service: Arc<WindowCalculationService<N, E, W>>,
}

/// Shared state of the isolated candidate router.
#[derive(Clone)]
pub(crate) struct CandidateHttpState {
    pub app: AppState,
    pub windows: Arc<astral_calculator::runtime::WindowService<SwissEphemerisEngine>>,
    pub capacity: Arc<tokio::sync::Semaphore>,
}

impl CandidateHttpState {
    pub fn new(app: AppState, policy: astral_calculator::application::ports::WindowPolicy) -> Self {
        let engine =
            SwissEphemerisEngine::new(astral_calculator::bootstrap::env::ephemeris_path_from_env());
        let windows = astral_calculator::runtime::build_window_service(
            app.pool.clone(),
            engine,
            astral_calculator::bootstrap::env::runtime_options_from_env(),
            policy,
        );
        let capacity = windows.capacity.clone();
        Self {
            app,
            windows: Arc::new(windows),
            capacity,
        }
    }
}

impl<N, E, W> Clone for WindowHttpState<N, E, W> {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            service: self.service.clone(),
        }
    }
}
