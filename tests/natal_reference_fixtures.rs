use astral_llm_domain::AstroBasisItem;
use astral_llm_providers::{
    FakeProvider, LlmProvider, LlmProviderError, ProviderGenerationRequest,
    ProviderGenerationResponse,
};
use serde_json::Value;

pub async fn response(
    request: ProviderGenerationRequest,
) -> Result<ProviderGenerationResponse, LlmProviderError> {
    let mut response = FakeProvider.generate(request.clone()).await?;
    let step = request.metadata.prompt_trace_step.as_deref();
    if matches!(step, Some("chapter_generate" | "final_synthesis_generate")) {
        let json = response.parsed_json.as_mut().unwrap();
        json["body"] = generated_body(
            request
                .metadata
                .chapter_code
                .as_deref()
                .unwrap_or("synthesis"),
        )
        .into();
        let basis = evidence(&request);
        if !basis.is_empty() {
            json["astro_basis"] = serde_json::to_value(basis).unwrap();
        }
        response.raw_text = json.to_string();
    }
    Ok(response)
}

fn evidence(request: &ProviderGenerationRequest) -> Vec<AstroBasisItem> {
    let mut ids = Vec::new();
    for message in &request.messages {
        let content = &message.content;
        let parsed = serde_json::from_str::<Value>(content).ok().or_else(|| {
            let start = content.find("--- BEGIN ASTRO DATA")?;
            let end = content.find("--- END ASTRO DATA")?;
            let slice = content.get(start..end)?;
            serde_json::from_str(slice[slice.find('{')?..].trim()).ok()
        });
        let Some(value) = parsed else { continue };
        if value["_type"] != "chapter_evidence_pack" {
            continue;
        }
        for tier in ["core", "supporting", "nuance"] {
            for item in value[tier].as_array().into_iter().flatten() {
                if let Some(id) = item["fact_id"].as_str() {
                    if !ids.iter().any(|existing: &String| existing == id) {
                        ids.push(id.to_owned());
                    }
                }
            }
        }
    }
    ids.into_iter()
        .enumerate()
        .map(|(index, id)| AstroBasisItem {
            fact_id: Some(id),
            label: None,
            factor: if index == 0 {
                "placement"
            } else {
                "supporting"
            }
            .into(),
            interpretive_role: if index == 0 { "core" } else { "supporting" }.into(),
        })
        .collect()
}

fn generated_body(code: &str) -> String {
    let nouns = [
        "regard", "rythme", "jugement", "dialogue", "parcours", "élan", "besoin", "travail",
        "ancrage", "projet", "souffle", "désir",
    ];
    let adjectives = [
        "attentif", "prudent", "créatif", "sensible", "patient", "ouvert", "constant", "nuancé",
    ];
    let verbs = [
        "éclaire",
        "transforme",
        "accompagne",
        "interroge",
        "structure",
        "renouvelle",
        "soutient",
        "enrichit",
        "oriente",
        "clarifie",
        "stimule",
        "éveille",
    ];
    let objects = [
        "le choix",
        "le lien",
        "le récit",
        "le désir",
        "le projet",
        "le geste",
        "le cadre",
        "le dialogue",
        "le travail",
        "le repos",
        "le regard",
        "le rythme",
    ];
    let mut sentences = Vec::new();
    for (index, noun) in nouns.iter().enumerate() {
        for (offset, adjective) in adjectives.iter().enumerate() {
            let verb = verbs[(index + offset) % verbs.len()];
            sentences.push(format!(
                "Votre {noun} {adjective} {verb} {} {adjective}.",
                objects[index]
            ));
        }
    }
    format!(
        "Le domaine {code} offre une perspective symbolique. {}",
        sentences.join(" ")
    )
}
