//! Réglages et dossiers. Mêmes fichiers que la version .NET.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// Aucune clé dans le code : elle se saisit dans Paramètres et reste
/// dans `%APPDATA%\Allium\config.json`, hors du dépôt Git.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub theme: String,
    /// Barre latérale réduite (auparavant dans le localStorage de WebView2).
    pub sidebar_collapsed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:8080/v1".into(),
            api_key: String::new(),
            model: "Qwen3.5-9B".into(),
            theme: "emerald".into(),
            sidebar_collapsed: false,
        }
    }
}

fn app_data() -> PathBuf {
    env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| Path::new(&home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn dir() -> PathBuf {
    app_data().join("Allium")
}

pub fn db_path() -> PathBuf {
    dir().join("allium_chats.db")
}

fn config_path() -> PathBuf {
    dir().join("config.json")
}

pub fn ensure_folders() -> io::Result<()> {
    fs::create_dir_all(dir())?;
    migrate_database();
    let config = config_path();
    let old = app_data().join("Garlic").join("config.json");
    if !config.exists() && old.is_file() {
        let _ = fs::copy(old, config);
    }
    Ok(())
}

/// Reprend la base d'une version précédente (ou de l'ancien nom) au premier lancement.
fn migrate_database() {
    let target = db_path();
    if target.exists() {
        return;
    }
    let mut candidates = vec![app_data().join("Garlic").join("garlic_chats.db")];
    let exe = env::current_exe().ok();
    let folders = env::current_dir()
        .into_iter()
        .chain(exe.iter().flat_map(|exe| exe.ancestors().skip(1).take(5)).map(Path::to_path_buf));
    for folder in folders {
        candidates.push(folder.join("allium_chats.db"));
        candidates.push(folder.join("garlic_chats.db"));
    }
    for candidate in candidates {
        if candidate.is_file() && fs::copy(&candidate, &target).is_ok() {
            return;
        }
    }
}

pub fn load() -> Settings {
    fs::read_to_string(config_path())
        .ok()
        .and_then(|raw| serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default()
}

pub fn save(settings: &Settings) -> io::Result<()> {
    fs::create_dir_all(dir())?;
    // Écriture en deux temps : une coupure ne peut pas laisser un fichier à moitié écrit.
    let path = config_path();
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, serde_json::to_string_pretty(settings)?)?;
    fs::rename(temp, path)
}
