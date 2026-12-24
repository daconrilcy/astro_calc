//! API publique du crate `astral_calculator`.

/// Ports applicatifs indépendants des adaptateurs SQL concrets.
pub mod application;
pub mod astrology;
/// Bootstrap des variables d'environnement, de la CLI et de la connexion DB.
pub mod bootstrap;
/// Contrats métier purs partagés entre les fonctionnalités.
pub mod domain;
/// Orchestration des calculs et assemblage des réponses runtime.
pub mod engine;
/// Produits exposés par le calculateur: natal, simplified et horoscope.
pub mod features;
/// Adaptateurs d'infrastructure, principalement l'accès PostgreSQL.
pub mod infra;
/// Construction du runtime prêt à exécuter une demande complète.
pub mod runtime;
/// Outils transverses sans dépendance métier produit.
pub mod shared;
