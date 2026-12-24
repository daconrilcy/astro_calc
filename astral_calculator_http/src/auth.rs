//! Middleware d'authentification applique aux routes protegees du service HTTP.
//! Le module autorise certaines routes publiques, puis verifie une cle API via
//! `Authorization: Bearer ...` ou `x-api-key` selon la configuration.

use axum::{body::Body, extract::State, http::Request, middleware::Next, response::Response};

use crate::error;
use crate::state::AppState;

/// Verifie si la requete peut continuer vers le routeur protege.
/// Les routes publiques passent sans controle; sinon la cle fournie est comparee
/// en temps quasi constant pour limiter les risques de fuite par temporisation.
pub async fn require_api_key(
    State(state): State<AppState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    if !state.config.requires_auth() || is_public_path(request.uri().path()) {
        return next.run(request).await;
    }

    let expected = state.config.api_key.as_deref().unwrap_or("");
    let token = bearer_token(request.headers().get("authorization")).or_else(|| {
        request
            .headers()
            .get("x-api-key")
            .and_then(|v| v.to_str().ok())
    });

    if token.is_some_and(|t| constant_time_eq(t, expected)) {
        next.run(request).await
    } else {
        error::unauthorized()
    }
}

/// Extrait un token Bearer depuis un en-tete HTTP `Authorization`.
/// Retourne `None` si le format est invalide ou si le jeton est vide.
fn bearer_token(value: Option<&axum::http::HeaderValue>) -> Option<&str> {
    let raw = value?.to_str().ok()?;
    let scheme_end = raw.find(' ')?;
    if !raw[..scheme_end].eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = raw[scheme_end + 1..].trim();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

/// Indique si le chemin fait partie des routes exposes sans authentification.
fn is_public_path(path: &str) -> bool {
    matches!(
        path,
        "/health" | "/health/live" | "/health/ready" | "/v1/contracts" | "/openapi.yaml"
    ) || path.starts_with("/v1/schemas/")
}

/// Compare deux chaines en limitant les variations de temps d'execution.
/// Cette comparaison n'est utilisee que pour des secrets de meme longueur.
fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes()
        .zip(b.bytes())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

/// Identifiants de reprise reçus après authentification du client technique.
#[derive(Clone)]
pub(crate) struct WindowHeaders {
    pub access: astral_calculator::application::ports::WindowAccess,
    pub resume: bool,
}

pub(crate) fn window_headers(
    config: &crate::config::AppConfig,
    headers: &axum::http::HeaderMap,
) -> Result<WindowHeaders, Response> {
    use astral_calculator::application::window_calculation::hash_window_credential;
    let expected = config
        .api_key
        .as_deref()
        .filter(|key| !key.trim().is_empty())
        .ok_or_else(error::unauthorized)?;
    let token = bearer_token(headers.get("authorization")).or_else(|| {
        headers
            .get("x-api-key")
            .and_then(|value| value.to_str().ok())
    });
    if !token.is_some_and(|token| constant_time_eq(token, expected)) {
        return Err(error::unauthorized());
    }
    let key = single_header(headers, "idempotency-key")
        .filter(|key| {
            !key.is_empty() && key.len() <= 128 && key.bytes().all(|c| c.is_ascii_graphic())
        })
        .ok_or_else(error::unauthorized)?;
    let secret = single_header(headers, "x-window-resume-secret")
        .filter(|secret| {
            secret.len() >= 32
                && secret.len() <= 128
                && secret.len() % 2 == 0
                && secret.bytes().all(|c| c.is_ascii_hexdigit())
        })
        .ok_or_else(error::unauthorized)?;
    if headers.contains_key("x-window-resume")
        && single_header(headers, "x-window-resume").is_none()
    {
        return Err(error::bad_window_request());
    }
    let resume = match single_header(headers, "x-window-resume") {
        None => false,
        Some("true") => true,
        Some(_) => return Err(error::bad_window_request()),
    };
    let technical = hash_window_credential("technical-client", expected);
    let owner = if headers.contains_key("x-window-requester-secret") {
        Some(valid_secret(headers, "x-window-requester-secret").ok_or_else(error::unauthorized)?)
    } else {
        None
    };
    let scope_hash = owner.map_or_else(
        || technical.clone(),
        |owner| {
            hash_window_credential(
                "technical-requester",
                &format!(
                    "{technical}:{}",
                    hash_window_credential("requester-secret", owner)
                ),
            )
        },
    );
    Ok(WindowHeaders {
        access: astral_calculator::application::ports::WindowAccess {
            scope_hash,
            quota_by_secret: owner.is_none(),
            key_hash: hash_window_credential("idempotency-key", key),
            secret_hash: Some(hash_window_credential("resume-secret", secret)),
        },
        resume,
    })
}

fn single_header<'a>(headers: &'a axum::http::HeaderMap, name: &'static str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    if values.next().is_some() {
        None
    } else {
        Some(value)
    }
}

/// Authenticated technical identity used by both natal and horoscope requests.
#[derive(Clone)]
pub(crate) struct CandidateAuth {
    pub scope: String,
}

pub(crate) async fn candidate_auth(
    State(config): State<crate::config::AppConfig>,
    mut request: Request<Body>,
    next: Next,
) -> Response {
    let Some(expected) = config
        .api_key
        .as_deref()
        .filter(|key| !key.trim().is_empty())
    else {
        return error::unauthorized();
    };
    let token = bearer_token(request.headers().get("authorization")).or_else(|| {
        request
            .headers()
            .get("x-api-key")
            .and_then(|value| value.to_str().ok())
    });
    if !token.is_some_and(|token| constant_time_eq(token, expected)) {
        return error::unauthorized();
    }
    let hash = astral_calculator::application::window_calculation::hash_window_credential;
    let technical_scope = hash("technical-client", expected);
    let scope = if request.headers().contains_key("x-window-resume-secret") {
        let Some(secret) = valid_secret(request.headers(), "x-window-resume-secret") else {
            return error::unauthorized();
        };
        let secret_hash = hash("resume-secret", secret);
        hash(
            "technical-client-with-resume-secret",
            &format!("{technical_scope}:{secret_hash}"),
        )
    } else {
        technical_scope
    };
    request.extensions_mut().insert(CandidateAuth { scope });
    next.run(request).await
}

pub(crate) fn candidate_idempotency_key(
    headers: &axum::http::HeaderMap,
) -> Result<Option<String>, Response> {
    if !headers.contains_key("idempotency-key") {
        return Ok(None);
    }
    single_header(headers, "idempotency-key")
        .filter(|key| {
            !key.is_empty() && key.len() <= 128 && key.bytes().all(|c| c.is_ascii_graphic())
        })
        .map(|key| Some(key.to_owned()))
        .ok_or_else(error::bad_window_request)
}

fn valid_secret<'a>(headers: &'a axum::http::HeaderMap, name: &'static str) -> Option<&'a str> {
    single_header(headers, name).filter(|secret| {
        (32..=128).contains(&secret.len())
            && secret.len() % 2 == 0
            && secret.bytes().all(|c| c.is_ascii_hexdigit())
    })
}
