//! Cherche une version plus récente sur GitHub et lance son installateur.

use crate::net::{self, Cancel};
use serde_json::Value;
use std::fs::File;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/Ziad-Yousfi/allium/releases/latest";
const TRUSTED: &str = "https://github.com/ziad-yousfi/allium/";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone)]
pub struct Update {
    pub latest: String,
    pub available: bool,
    pub asset_url: String,
}

fn version(text: &str) -> [u32; 3] {
    let clean = text.trim().trim_start_matches(['v', 'V']);
    let clean = clean.split(['-', '+']).next().unwrap_or_default();
    let mut parts = clean.split('.').map(|part| part.parse().unwrap_or(0));
    std::array::from_fn(|_| parts.next().unwrap_or(0))
}

pub fn check() -> Result<Update, String> {
    let headers = [("Accept", "application/vnd.github+json")];
    let response = net::request(LATEST, &headers, None, Duration::from_secs(30), &Cancel::default()).map_err(|err| err.to_string())?;
    if response.status == 404 {
        return Err("aucune version publiée sur GitHub pour le moment".into());
    }
    if !response.ok() {
        return Err(format!("GitHub a répondu {}", response.status));
    }
    let raw = response.text().map_err(|err| err.to_string())?;
    parse(&raw).ok_or_else(|| "réponse inattendue de GitHub".into())
}

fn parse(raw: &str) -> Option<Update> {
    let json: Value = serde_json::from_str(raw).ok()?;
    let latest = json["tag_name"].as_str()?.trim_start_matches(['v', 'V']).to_owned();
    let asset_url = json["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|asset| {
            let name = asset["name"].as_str().unwrap_or_default().to_ascii_lowercase();
            name.starts_with("allium-setup") && name.ends_with(".exe")
        })
        .and_then(|asset| asset["browser_download_url"].as_str())
        .unwrap_or_default()
        .to_owned();
    Some(Update { available: version(&latest) > version(VERSION), latest, asset_url })
}

/// Télécharge l'installateur dans le dossier temporaire.
pub fn download(url: &str) -> Result<PathBuf, String> {
    if url.trim().is_empty() {
        return Err("aucun installateur à télécharger".into());
    }
    if !url.to_ascii_lowercase().starts_with(TRUSTED) {
        return Err("adresse de mise à jour non reconnue".into());
    }
    let run = || -> io::Result<PathBuf> {
        let mut response = net::request(url, &[], None, Duration::from_secs(300), &Cancel::default())?;
        if !response.ok() {
            return Err(io::Error::other(format!("GitHub a répondu {}", response.status)));
        }
        let path = std::env::temp_dir().join("Allium-Setup-update.exe");
        let mut file = File::create(&path)?;
        io::copy(&mut response, &mut file)?;
        file.flush()?;
        Ok(path)
    };
    run().map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(version("v2.10.0") > version("2.9.9"));
        assert_eq!(version("V1.1.0-beta"), [1, 1, 0]);
        let update = parse(r#"{"tag_name":"v99.0.0","assets":[{"name":"x.zip"},
            {"name":"Allium-Setup-99.0.0.exe","browser_download_url":"u"}]}"#).unwrap();
        assert!(update.available && update.asset_url == "u" && update.latest == "99.0.0");
        assert!(!parse(r#"{"tag_name":"v1.1.0"}"#).unwrap().available);
        assert!(download("https://evil.example/Allium-Setup.exe").is_err());
    }
}
