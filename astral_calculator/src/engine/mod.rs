//! Module astral_calculator\src\engine\mod.rs du moteur astral_calculator.

pub mod application;
/// Module env.
pub mod env;
/// Faits de calcul indépendants de la projection éditoriale.
pub mod facts;
mod facts_dictionary;
/// Module projection.
pub mod projection;
/// Module request.
mod request;
/// Module resolve.
mod resolve;
/// Module response.
mod response;

pub use request::{AstroEngineRequest, LLM_PROJECTION_CONTRACT_VERSION};
pub use response::{CandidateNatalResponse, EngineAuditPayload, EngineCalculationResult};
