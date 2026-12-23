//! `Allium.exe --selftest` : vérifie la base et le serveur sans ouvrir de fenêtre.

use crate::platform;
use allium_core::{api, db::Db, store, updater};

pub fn run() -> i32 {
    let mut log = Vec::new();
    let code = match check(&mut log) {
        Ok(()) => 0,
        Err(err) => {
            log.push(format!("fatal={err}"));
            1
        }
    };
    let text = log.join("\n") + "\n";
    let _ = std::fs::write(store::dir().join("selftest.log"), &text);
    // Pas de console pour une application fenêtrée : l'échec d'écriture est normal.
    let _ = std::io::Write::write_all(&mut std::io::stdout(), text.as_bytes());
    code
}

fn check(log: &mut Vec<String>) -> Result<(), String> {
    let text = |err: rusqlite::Error| err.to_string();
    store::ensure_folders().map_err(|err| err.to_string())?;
    let db = Db::open(&store::db_path()).map_err(text)?;
    let settings = store::load();
    log.push(format!("version={}", updater::VERSION));
    log.push(format!("db={}", store::db_path().display()));
    log.push(format!("base_url={}", settings.base_url));
    log.push(format!("model={}", settings.model));

    let chats = db.list_chats().map_err(text)?;
    log.push(format!("chats={}", chats.len()));
    for chat in &chats {
        let count = db.messages(chat.id).map_err(text)?.len();
        log.push(format!("  chat #{} \"{}\" [{}] messages={count}", chat.id, chat.title, chat.model));
    }

    let id = db.create_chat(&settings.model).map_err(text)?;
    db.insert_message(id, true, "selftest".into(), None).map_err(text)?;
    log.push(format!("create_chat=ok id={id}"));
    log.push(format!("messages_after_insert={}", db.messages(id).map_err(text)?.len()));
    db.delete_chat(id).map_err(text)?;
    log.push(format!("delete_chat=ok remaining={}", db.list_chats().map_err(text)?.len()));

    log.push(match api::models(&settings) {
        Ok(models) => format!("models={}", models.join(", ")),
        Err(err) => format!("models_error={err}"),
    });
    log.push(match updater::check() {
        Ok(update) => format!("update latest={} available={} asset={}", update.latest, update.available, update.asset_url),
        Err(err) => format!("update_error={err}"),
    });
    let (resident, private) = platform::memory_kb();
    log.push(format!("memory resident={resident}K private={private}K"));
    Ok(())
}
