//! API compatible OpenAI : liste des modèles et réponse diffusée (SSE).

use crate::net::{self, Cancel};
use crate::store::Settings;
use serde::Deserialize;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::time::Duration;

const MAX_TOKENS: u32 = 2048;
const TIMEOUT: Duration = Duration::from_secs(600);
pub const STOPPED: &str = "génération arrêtée";

type Result<T> = std::result::Result<T, String>;

fn url(settings: &Settings, path: &str) -> String {
    format!("{}{path}", settings.base_url.trim().trim_end_matches('/'))
}

fn text(err: std::io::Error) -> String {
    err.to_string()
}

fn send(settings: &Settings, path: &str, body: Option<&str>, timeout: Duration, cancel: &Cancel) -> Result<net::Response> {
    let bearer = format!("Bearer {}", settings.api_key.trim());
    net::request(&url(settings, path), &[("Authorization", &bearer)], body.map(str::as_bytes), timeout, cancel).map_err(text)
}

pub fn message_json(role: &str, content: &str) -> String {
    let quote = |text| serde_json::to_string(text).unwrap_or_default();
    format!("{{\"role\":{},\"content\":{}}}", quote(role), quote(content))
}

pub fn models(settings: &Settings) -> Result<Vec<String>> {
    let response = send(settings, "/models", None, Duration::from_secs(8), &Cancel::default())?;
    if !response.ok() {
        return Err(format!("le serveur a répondu {}", response.status));
    }
    let json: Value = serde_json::from_str(&response.text().map_err(text)?).map_err(|err| err.to_string())?;
    Ok(json["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item["id"].as_str())
        .filter(|name| !name.trim().is_empty())
        .map(str::to_owned)
        .collect())
}

#[derive(Deserialize)]
struct Event {
    model: Option<String>,
    #[serde(default)]
    choices: Vec<Choice>,
    error: Option<Value>,
}

#[derive(Deserialize)]
struct Choice {
    #[serde(default)]
    delta: Delta,
}

#[derive(Default, Deserialize)]
struct Delta {
    content: Option<String>,
}

fn body(model: &str, history: &str, stream: bool, max_tokens: u32) -> String {
    let model = serde_json::to_string(model).unwrap_or_default();
    format!("{{\"model\":{model},\"messages\":{history},\"stream\":{stream},\"max_tokens\":{max_tokens}}}")
}

/// Envoie l'historique et diffuse la réponse morceau par morceau.
/// Rend le nom du modèle qui a répondu ; le texte passe entièrement par `on_piece`.
pub fn chat(settings: &Settings, model: &str, history: &str, cancel: &Cancel, mut on_piece: impl FnMut(String)) -> Result<String> {
    let response = send(settings, "/chat/completions", Some(&body(model, history, true, MAX_TOKENS)), TIMEOUT, cancel)
        .map_err(|err| if cancel.is_cancelled() { STOPPED.to_owned() } else { err })?;
    if !response.ok() {
        let status = response.status;
        return Err(http_error(status, &response.text().map_err(text)?));
    }

    let mut used = model.to_owned();
    let mut received = false;
    let mut reader = BufReader::with_capacity(4096, response);
    let mut line = Vec::new();
    loop {
        line.clear();
        match (&mut reader).take(16 * 1024 * 1024).read_until(b'\n', &mut line) {
            Ok(0) => break,
            Ok(_) => {}
            // L'utilisateur a arrêté : on garde le texte déjà reçu.
            Err(_) if cancel.is_cancelled() => break,
            Err(err) => return Err(text(err)),
        }
        let Some(data) = line.strip_prefix(b"data:") else { continue };
        let data = data.trim_ascii();
        if data == b"[DONE]" {
            break;
        }
        let Ok(event) = serde_json::from_slice::<Event>(data) else { continue };
        if event.error.as_ref().is_some_and(|error| !error.is_null()) {
            return Err(http_error(0, &String::from_utf8_lossy(data)));
        }
        if let Some(name) = event.model {
            used = name;
        }
        let piece = event.choices.into_iter().next().and_then(|choice| choice.delta.content);
        if let Some(piece) = piece.filter(|piece| !piece.is_empty()) {
            received = true;
            on_piece(piece);
        }
    }

    if received {
        return Ok(used);
    }
    if cancel.is_cancelled() {
        return Err(STOPPED.into());
    }
    // Serveur sans diffusion : on redemande la réponse en une fois.
    let (content, used) = complete(settings, model, history, MAX_TOKENS, TIMEOUT, cancel)?;
    on_piece(content);
    Ok(used)
}

/// Réponse complète, sans diffusion.
pub fn complete(
    settings: &Settings,
    model: &str,
    history: &str,
    max_tokens: u32,
    timeout: Duration,
    cancel: &Cancel,
) -> Result<(String, String)> {
    let run = || {
        let response = send(settings, "/chat/completions", Some(&body(model, history, false, max_tokens)), timeout, cancel)?;
        let status = response.status;
        Ok::<_, String>((response.ok(), status, response.text().map_err(text)?))
    };
    let (ok, status, raw) = run().map_err(|err| if cancel.is_cancelled() { STOPPED.to_owned() } else { err })?;
    if !ok {
        return Err(http_error(status, &raw));
    }
    let json: Value = serde_json::from_str(&raw).map_err(|_| "réponse inattendue du serveur".to_owned())?;
    if json.get("error").is_some_and(|error| !error.is_null()) {
        return Err(http_error(0, &raw));
    }
    let content = json["choices"][0]["message"]["content"].as_str().unwrap_or_default();
    if content.trim().is_empty() {
        return Err("le serveur a renvoyé une réponse vide".into());
    }
    Ok((content.to_owned(), json["model"].as_str().unwrap_or(model).to_owned()))
}

fn http_error(code: u16, body: &str) -> String {
    let mut message = body.trim().to_owned();
    if let Ok(json) = serde_json::from_str::<Value>(body) {
        let error = &json["error"];
        if let Some(text) = error.as_str().or_else(|| error["message"].as_str()) {
            message = text.to_owned();
        }
        let detail = match &error["code"] {
            Value::Null => String::new(),
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        if !detail.trim().is_empty() {
            message = format!("{message} ({detail})");
        }
    }
    if message.is_empty() {
        message = "erreur du serveur".into();
    }
    if message.chars().count() > 600 {
        message = message.chars().take(600).chain(['…']).collect();
    }
    if code == 0 { message } else { format!("HTTP {code} : {message}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::tests::serve;

    fn ask(replies: Vec<&'static str>) -> (Result<String>, String) {
        let settings = Settings { base_url: serve(replies) + "/v1/", ..Default::default() };
        let mut all = String::new();
        let used = chat(&settings, "m", "[]", &Cancel::default(), |piece| all.push_str(&piece));
        (used, all)
    }

    #[test]
    fn streams() {
        let (used, all) = ask(vec![concat!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n",
            ": ping\n\ndata: {\"model\":\"vrai\",\"choices\":[{\"delta\":{\"role\":\"assistant\",\"content\":null}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"é\"}}]}\r\n\r\ndata: pas du json\n\n",
            "data: {\"choices\":[]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"té 🌱\"}}]}\n\ndata: [DONE]\n\n",
        )]);
        assert_eq!((used.unwrap().as_str(), all.as_str()), ("vrai", "été 🌱"));
    }

    #[test]
    fn falls_back_without_streaming() {
        let (used, all) = ask(vec![
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}",
            "HTTP/1.1 200 OK\r\n\r\n{\"model\":\"x\",\"choices\":[{\"message\":{\"content\":\"entier\"}}]}",
        ]);
        assert_eq!((used.unwrap().as_str(), all.as_str()), ("x", "entier"));
    }

    #[test]
    fn errors_are_readable() {
        let (used, _) = ask(vec![
            "HTTP/1.1 503 Busy\r\n\r\n{\"error\":{\"message\":\"modèle en chargement\",\"code\":\"loading\"}}",
        ]);
        assert_eq!(used.unwrap_err(), "HTTP 503 : modèle en chargement (loading)");
        assert_eq!(http_error(401, "{\"error\":\"clé refusée\"}"), "HTTP 401 : clé refusée");
        assert_eq!(http_error(500, ""), "HTTP 500 : erreur du serveur");
    }
}
