//! Module astral_calculator\src\features\natal\application\mod.rs du moteur astral_calculator.

use async_trait::async_trait;

use crate::domain::RuntimeOptions;

pub mod natal_calculation_service;
mod reuse_policy;
mod snapshot_loader;
mod workflow;

pub use natal_calculation_service::NatalCalculationService;

#[async_trait]
pub trait NatalCalculationCapability: Send + Sync {
    fn options(&self) -> &RuntimeOptions;
}
