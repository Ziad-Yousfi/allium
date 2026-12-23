//! Historique SQLite. Schéma identique à la version .NET : la base existante est reprise telle quelle.

use chrono::Utc;
use rusqlite::{Connection, Result, params};
use std::path::Path;

pub const NEW_CHAT: &str = "Nouveau chat";

pub struct Chat {
    pub id: i64,
    pub title: String,
    pub model: String,
    /// Dernière activité, en secondes Unix (`None` si la date est illisible).
    pub updated: Option<i64>,
}

pub struct Message {
    pub id: i64,
    pub user: bool,
    pub content: String,
    pub model: Option<String>,
    pub created: Option<i64>,
}

fn now() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn unix(text: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(text).ok().map(|date| date.timestamp())
}

pub struct Db(Connection);

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        // Cache de 256 Ko au lieu de 2 Mo : largement assez pour un historique de chat.
        conn.execute_batch(
            "PRAGMA cache_size = -256;
             PRAGMA busy_timeout = 3000;
             CREATE TABLE IF NOT EXISTS chats (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL DEFAULT 'Nouveau chat',
                model TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS messages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                chat_id INTEGER NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                model TEXT,
                created_at TEXT NOT NULL,
                FOREIGN KEY (chat_id) REFERENCES chats(id) ON DELETE CASCADE
             );
             CREATE INDEX IF NOT EXISTS idx_messages_chat ON messages(chat_id, id);",
        )?;
        Ok(Self(conn))
    }

    pub fn list_chats(&self) -> Result<Vec<Chat>> {
        self.0
            .prepare("SELECT id, title, model, updated_at FROM chats ORDER BY updated_at DESC, id DESC")?
            .query_map([], |row| {
                Ok(Chat {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    model: row.get(2)?,
                    updated: unix(row.get_ref(3)?.as_str()?),
                })
            })?
            .collect()
    }

    pub fn create_chat(&self, model: &str) -> Result<i64> {
        let now = now();
        self.0.execute(
            "INSERT INTO chats (title, model, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
            params![NEW_CHAT, model, now],
        )?;
        Ok(self.0.last_insert_rowid())
    }

    pub fn rename_chat(&self, chat: i64, title: &str) -> Result<()> {
        self.0.execute("UPDATE chats SET title = ?1 WHERE id = ?2", params![title, chat])?;
        Ok(())
    }

    pub fn set_chat_model(&self, chat: i64, model: &str) -> Result<()> {
        self.0.execute(
            "UPDATE chats SET model = ?1, updated_at = ?2 WHERE id = ?3",
            params![model, now(), chat],
        )?;
        Ok(())
    }

    pub fn delete_chat(&self, chat: i64) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        tx.execute("DELETE FROM messages WHERE chat_id = ?1", [chat])?;
        tx.execute("DELETE FROM chats WHERE id = ?1", [chat])?;
        tx.commit()
    }

    pub fn messages(&self, chat: i64) -> Result<Vec<Message>> {
        self.0
            .prepare("SELECT id, role, content, model, created_at FROM messages WHERE chat_id = ?1 ORDER BY id")?
            .query_map([chat], |row| {
                Ok(Message {
                    id: row.get(0)?,
                    user: row.get_ref(1)?.as_str()? == "user",
                    content: row.get(2)?,
                    model: row.get(3)?,
                    created: unix(row.get_ref(4)?.as_str()?),
                })
            })?
            .collect()
    }

    pub fn insert_message(&self, chat: i64, user: bool, content: String, model: Option<String>) -> Result<Message> {
        let role = if user { "user" } else { "assistant" };
        let now = now();
        self.0.execute(
            "INSERT INTO messages (chat_id, role, content, model, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![chat, role, content, model, now],
        )?;
        Ok(Message { id: self.0.last_insert_rowid(), user, content, model, created: unix(&now) })
    }

    pub fn delete_message(&self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM messages WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Note l'activité du chat et lui donne un titre tiré du premier message.
    pub fn touch_chat(&self, chat: i64, model: &str, first_message: &str) -> Result<()> {
        self.set_chat_model(chat, model)?;
        self.0.execute(
            "UPDATE chats SET title = ?1 WHERE id = ?2 AND (title = ?3 OR title = '')",
            params![title_from(first_message), chat, NEW_CHAT],
        )?;
        Ok(())
    }

    /// Historique envoyé au serveur, déjà écrit en JSON (tableau `messages`).
    pub fn history_json(&self, chat: i64) -> Result<String> {
        let mut stmt = self.0.prepare(
            "SELECT role, content FROM messages
             WHERE chat_id = ?1 AND role IN ('user', 'assistant') ORDER BY id",
        )?;
        let mut rows = stmt.query([chat])?;
        let mut json = String::from("[");
        while let Some(row) = rows.next()? {
            if json.len() > 1 {
                json.push(',');
            }
            json.push_str(&crate::api::message_json(row.get_ref(0)?.as_str()?, row.get_ref(1)?.as_str()?));
        }
        json.push(']');
        Ok(json)
    }
}

fn title_from(message: &str) -> String {
    let mut flat = String::new();
    for word in message.split_whitespace() {
        if !flat.is_empty() {
            flat.push(' ');
        }
        flat.push_str(word);
        if flat.len() > 1024 {
            break;
        }
    }
    match flat.char_indices().nth(52) {
        Some((cut, _)) => format!("{}…", flat[..cut].trim_end()),
        None => flat,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let db = Db::open(Path::new(":memory:")).unwrap();
        let chat = db.create_chat("m").unwrap();
        db.insert_message(chat, true, "salut \"toi\"\n".into(), None).unwrap();
        db.insert_message(chat, false, "ok".into(), Some("m2".into())).unwrap();
        db.touch_chat(chat, "m3", "  salut\n toi ").unwrap();
        let chats = db.list_chats().unwrap();
        assert_eq!((chats[0].title.as_str(), chats[0].model.as_str()), ("salut toi", "m3"));
        assert!(chats[0].updated.is_some());
        // Un titre déjà choisi ne change plus.
        db.touch_chat(chat, "m3", "autre").unwrap();
        assert_eq!(db.list_chats().unwrap()[0].title, "salut toi");
        let json: serde_json::Value = serde_json::from_str(&db.history_json(chat).unwrap()).unwrap();
        assert_eq!(json[0]["content"], "salut \"toi\"\n");
        assert_eq!(json[1]["role"], "assistant");
        db.delete_chat(chat).unwrap();
        assert!(db.messages(chat).unwrap().is_empty() && db.list_chats().unwrap().is_empty());
    }

    #[test]
    fn long_titles_are_cut_on_characters() {
        let title = title_from(&"é".repeat(80));
        assert_eq!(title.chars().count(), 53);
        assert!(title.ends_with('…'));
    }
}
