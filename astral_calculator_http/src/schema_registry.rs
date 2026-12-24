//! Charge, conserve et valide les schemas JSON exposes par le service HTTP.
//! Le registre garde les versions canoniques en memoire pour la validation et la
//! publication des liens de contrat.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use jsonschema::JSONSchema;
use serde_json::Value;

use crate::config::validate_path_within;

/// Contient les schemas bruts et les validateurs JSON Schema precompiles.
pub struct SchemaRegistry {
    schemas: HashMap<String, Value>,
    validators: HashMap<String, JSONSchema>,
}

impl SchemaRegistry {
    /// Charge tous les schemas connus depuis un repertoire donne.
    pub fn from_dir(dir: &Path) -> Result<Self, String> {
        Self::load(dir, false)
    }

    /// Registre de recette incluant les contrats candidats, sans activer les routes.
    pub fn candidate_from_dir(dir: &Path) -> Result<Self, String> {
        Self::load(dir, true)
    }

    fn load(dir: &Path, candidate: bool) -> Result<Self, String> {
        let mut registry = Self {
            schemas: HashMap::new(),
            validators: HashMap::new(),
        };

        let mut mappings = vec![
            (
                "astro_engine_request_v1",
                "astro_engine_request_v1.schema.json",
            ),
            (
                "astro_engine_response_v1",
                "astro_engine_response_v1.schema.json",
            ),
            ("natal_structured_v14", "natal_structured_v14.schema.json"),
            (
                "llm_projection_natal_v1",
                "llm_projection_natal_v1.schema.json",
            ),
            (
                "astro_simplified_natal_request_v1",
                "astro_simplified_natal_request_v1.schema.json",
            ),
            (
                "astro_simplified_natal_response_v1",
                "astro_simplified_natal_response_v1.schema.json",
            ),
            (
                "natal_simplified_structured_v1",
                "natal_simplified_structured_v1.schema.json",
            ),
            (
                "llm_projection_natal_simplified_v1",
                "llm_projection_natal_simplified_v1.schema.json",
            ),
            (
                "horoscope_calculation_request",
                "horoscope_calculation_request.schema.json",
            ),
            (
                "horoscope_calculation_response",
                "horoscope_calculation_response.schema.json",
            ),
            (
                "horoscope_period_calculation_request",
                "horoscope_period_calculation_request.schema.json",
            ),
            (
                "horoscope_period_calculation_response",
                "horoscope_period_calculation_response.schema.json",
            ),
        ];
        if candidate {
            mappings.extend([
                (
                    "astro_engine_request_v2",
                    "astro_engine_request_v2.schema.json",
                ),
                (
                    "astro_engine_response_v2",
                    "astro_engine_response_v2.schema.json",
                ),
                (
                    "astro_simplified_natal_request_v2",
                    "astro_simplified_natal_request_v2.schema.json",
                ),
                (
                    "astro_simplified_natal_response_v2",
                    "astro_simplified_natal_response_v2.schema.json",
                ),
                (
                    "horoscope_calculation_request_v2",
                    "horoscope_calculation_request_v2.schema.json",
                ),
                (
                    "horoscope_calculation_response_v2",
                    "horoscope_calculation_response_v2.schema.json",
                ),
                (
                    "horoscope_period_calculation_request_v2",
                    "horoscope_period_calculation_request_v2.schema.json",
                ),
                (
                    "horoscope_period_calculation_response_v2",
                    "horoscope_period_calculation_response_v2.schema.json",
                ),
                ("natal_facts_v1", "natal_facts_v1.schema.json"),
                (
                    "calculation_progress_v1",
                    "calculation_progress_v1.schema.json",
                ),
            ]);
        }

        let documents = local_documents(dir, &mappings)?;

        for (version, filename) in mappings {
            let path = dir.join(filename);
            let value = bundle_schema(filename, &documents)
                .map_err(|e| format!("failed to bundle {}: {e}", path.display()))?;
            let validator = JSONSchema::options()
                .compile(&value)
                .map_err(|e| format!("schema compile failed for {version}: {e}"))?;
            registry.schemas.insert(version.to_string(), value);
            registry.validators.insert(version.to_string(), validator);
        }

        Ok(registry)
    }

    /// Retourne le schema brut associe a une version donnee.
    pub fn get(&self, version: &str) -> Option<&Value> {
        self.schemas.get(version)
    }

    /// Verifie qu'un payload respecte un schema JSON connu.
    pub fn validate(&self, version: &str, payload: &Value) -> Result<(), Vec<String>> {
        let validator = self
            .validators
            .get(version)
            .ok_or_else(|| vec![format!("unknown schema version: {version}")])?;

        validator
            .validate(payload)
            .err()
            .map(|errors| errors.map(|e| e.to_string()).collect())
            .map_or(Ok(()), Err)
    }

    /// Chemins seuls, utilisables pour diagnostiquer une réponse sans journaliser son contenu.
    pub fn validation_paths(&self, version: &str, payload: &Value) -> Vec<String> {
        let Some(validator) = self.validators.get(version) else {
            return vec!["unknown schema".into()];
        };
        match validator.validate(payload) {
            Ok(()) => Vec::new(),
            Err(errors) => errors
                .map(|error| format!("{} ({})", error.instance_path, error.schema_path))
                .collect(),
        }
    }

    /// Construit la table des versions de contrats et de leurs URLs publiques.
    pub fn contract_links(&self) -> HashMap<String, String> {
        self.schemas
            .keys()
            .map(|version| (version.clone(), format!("/v1/schemas/{version}")))
            .collect()
    }
}

/// Les schémas publiés et les validateurs utilisent le même document autonome.
fn bundle_schema(filename: &str, documents: &HashMap<String, Value>) -> Result<Value, String> {
    let mut root = documents
        .get(&schema_id(filename))
        .ok_or_else(|| format!("unknown schema {filename}"))?
        .clone();
    let mut embedded = serde_json::Map::new();
    rewrite_refs(&mut root, None, documents, &mut embedded)?;
    if !embedded.is_empty() {
        let definitions = root
            .as_object_mut()
            .ok_or("schema must be an object")?
            .entry("$defs")
            .or_insert_with(|| Value::Object(Default::default()))
            .as_object_mut()
            .ok_or("schema definitions must be an object")?;
        for (key, document) in embedded {
            if definitions.insert(key.clone(), document).is_some() {
                return Err(format!("duplicate embedded schema {key}"));
            }
        }
    }
    Ok(root)
}

fn rewrite_refs(
    value: &mut Value,
    prefix: Option<&str>,
    documents: &HashMap<String, Value>,
    embedded: &mut serde_json::Map<String, Value>,
) -> Result<(), String> {
    match value {
        Value::Object(map) => {
            if let Some(reference) = map.get("$ref").and_then(Value::as_str).map(str::to_owned) {
                let (file, fragment) = reference.split_once('#').unwrap_or((&reference, ""));
                let rewritten = if file.is_empty() {
                    prefix.map(|p| format!("#{p}{fragment}"))
                } else {
                    let key = format!("embedded_{}", file.trim_end_matches(".schema.json"));
                    let path = format!("/$defs/{key}");
                    if !embedded.contains_key(&key) {
                        embedded.insert(key.clone(), Value::Null);
                        let mut document = documents
                            .get(&schema_id(file))
                            .ok_or_else(|| format!("unknown local schema {file}"))?
                            .clone();
                        let object = document.as_object_mut().ok_or("schema must be an object")?;
                        object.remove("$id");
                        object.remove("$schema");
                        rewrite_refs(&mut document, Some(&path), documents, embedded)?;
                        embedded.insert(key, document);
                    }
                    Some(format!("#{path}{fragment}"))
                };
                if let Some(rewritten) = rewritten {
                    map.insert("$ref".into(), Value::String(rewritten));
                }
            }
            for child in map.values_mut() {
                rewrite_refs(child, prefix, documents, embedded)?;
            }
        }
        Value::Array(values) => {
            for child in values {
                rewrite_refs(child, prefix, documents, embedded)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn schema_id(filename: &str) -> String {
    format!("https://astral-calculation.local/schemas/{filename}")
}

/// Charge uniquement les documents du répertoire autorisé et refuse les références distantes.
fn local_documents(
    dir: &Path,
    mappings: &[(&str, &str)],
) -> Result<HashMap<String, Value>, String> {
    let mut documents = HashMap::new();
    for (_, name) in mappings {
        let raw = fs::read_to_string(dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
        let mut value: Value = serde_json::from_str(&raw).map_err(|e| format!("{name}: {e}"))?;
        check_local_refs(&value, mappings)?;
        value["$id"] = Value::String(schema_id(name));
        documents.insert(schema_id(name), value);
    }
    Ok(documents)
}

fn check_local_refs(value: &Value, mappings: &[(&str, &str)]) -> Result<(), String> {
    match value {
        Value::Object(map) => {
            if let Some(reference) = map.get("$ref").and_then(Value::as_str) {
                let file = reference.split('#').next().unwrap_or_default();
                if !file.is_empty()
                    && (!file.ends_with(".schema.json")
                        || file.contains(['/', '\\', ':'])
                        || !mappings.iter().any(|(_, name)| *name == file))
                {
                    return Err(format!("invalid local schema reference: {reference}"));
                }
            }
            for child in map.values() {
                check_local_refs(child, mappings)?;
            }
        }
        Value::Array(values) => {
            for child in values {
                check_local_refs(child, mappings)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Lit le fichier OpenAPI en s'assurant qu'il reste dans le repertoire autorise.
pub fn openapi_bytes(path: &Path, allowed_dir: &Path) -> Result<Vec<u8>, String> {
    validate_path_within(path, allowed_dir)?;
    if !path.is_file() {
        return Err(format!("OpenAPI file not found: {}", path.display()));
    }
    fs::read(path).map_err(|e| format!("failed to read OpenAPI at {}: {e}", path.display()))
}

/// Renvoie le repertoire racine des contrats calcule a partir du depot.
pub fn repo_contracts_calculator_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("contracts")
        .join("calculator")
}
