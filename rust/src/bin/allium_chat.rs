//! Chat en ligne de commande (remplace `allium_chat.py`).

use allium_core::api;
use allium_core::net::Cancel;
use allium_core::store::{self, Settings};
use std::io::{self, BufRead, Write};
use std::time::{Duration, Instant};

/// (clé pour /m, nom court, modèle)
const MODELS: [(&str, &str, &str); 2] =
    [("qwen", "Qwen", "Qwen3.5-9B"), ("ternary", "Ternary", "Ternary Bonsai 2.5 27B")];

fn settings() -> Settings {
    let mut settings = store::load();
    let from_env = |name| std::env::var(name).ok().filter(|value| !value.is_empty());
    if let Some(url) = from_env("GARLIC_BASE_URL") {
        settings.base_url = url;
    }
    if let Some(key) = from_env("GARLIC_API_KEY") {
        settings.api_key = key;
    }
    settings
}

/// Force le chargement du modèle et attend qu'il soit prêt à répondre.
fn prepare(settings: &Settings, model: &str) -> bool {
    if api::models(settings).is_err() {
        println!("  Le serveur Allium n'est pas joignable.");
        return false;
    }
    let limit = Instant::now() + Duration::from_secs(180); // le chargement du 27B peut prendre ~90 s
    let ping = format!("[{}]", api::message_json("user", "ping"));
    let mut shown: Option<Instant> = None;
    while let Some(left) = limit.checked_duration_since(Instant::now()) {
        if api::complete(settings, model, &ping, 64, Duration::from_secs(30), &Cancel::default()).is_ok() {
            return true;
        }
        if shown.is_none_or(|at| at.elapsed() >= Duration::from_secs(20)) {
            println!("  Chargement du modèle en cours... ({} s)", left.as_secs());
            shown = Some(Instant::now());
        }
        std::thread::sleep(Duration::from_secs(5));
    }
    println!("  Délai dépassé : le modèle n'a pas pu être chargé.");
    false
}

fn main() -> io::Result<()> {
    let settings = settings();
    let mut current = 0;
    let mut history: Vec<String> = Vec::new();
    println!("Chat Allium - '/help' pour les commandes, 'quit' pour sortir");
    println!("Modèle actuel : {}", MODELS[current].2);
    if settings.api_key.is_empty() {
        println!("Aucune clé API. Renseigne-la dans l'application (Paramètres) ou avec GARLIC_API_KEY.");
    }

    let mut lines = io::stdin().lock().lines();
    loop {
        print!("Toi [{}] > ", MODELS[current].1);
        io::stdout().flush()?;
        let Some(line) = lines.next() else { break };
        let line = line?;
        let text = line.trim();
        let command = text.to_lowercase();
        match command.as_str() {
            "" => continue,
            "quit" | "exit" | "q" => break,
            "/new" => {
                history.clear();
                println!("Nouvelle conversation.");
                continue;
            }
            "/help" => {
                println!("Commandes : /m = basculer de modèle, /m qwen|ternary = choisir, /new = nouvelle conversation, quit = quitter");
                continue;
            }
            _ => {}
        }
        if command == "/m" || command.starts_with("/m ") {
            let wanted = command[2..].trim();
            let target = if wanted.is_empty() {
                Some(1 - current)
            } else {
                MODELS.iter().position(|(key, _, model)| *key == wanted || model.to_lowercase() == wanted)
            };
            let Some(target) = target else {
                println!("Usage : /m pour basculer, ou /m qwen|ternary pour choisir.");
                continue;
            };
            println!("\nMode sélectionné : {}", MODELS[target].2);
            if prepare(&settings, MODELS[target].2) {
                println!("Modèle prêt.");
                current = target;
            } else {
                println!("Impossible de charger {}. Retour à {}.", MODELS[target].2, MODELS[current].2);
            }
            continue;
        }

        history.push(api::message_json("user", text));
        let model = MODELS[current].2;
        let mut answer = String::new();
        println!("\nAllium :");
        let result = api::chat(&settings, model, &format!("[{}]", history.join(",")), &Cancel::default(), |piece| {
            print!("{piece}");
            let _ = io::stdout().flush();
            answer.push_str(&piece);
        });
        println!("\n");
        match result {
            Ok(used) => {
                if used != model {
                    println!("(Le serveur a répondu avec : {used})");
                }
                history.push(api::message_json("assistant", &answer));
            }
            Err(err) => {
                history.pop(); // on ne garde pas une question sans réponse
                println!("Erreur : {err}");
            }
        }
    }
    Ok(())
}
