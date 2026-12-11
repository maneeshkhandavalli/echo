//! Local dictation history (SQLite). Text only: audio is never stored.

use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, params};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    /// Unix epoch milliseconds.
    pub created_at: i64,
    pub text: String,
    pub duration_ms: i64,
    pub model_id: String,
    pub language: Option<String>,
    pub inserted: bool,
}

pub struct NewEntry<'a> {
    pub created_at: i64,
    pub text: &'a str,
    pub raw_text: &'a str,
    pub duration_ms: i64,
    pub model_id: &'a str,
    pub language: Option<&'a str>,
    pub inserted: bool,
}

pub struct History {
    conn: Mutex<Connection>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS dictations (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at  INTEGER NOT NULL,
    text        TEXT    NOT NULL,
    raw_text    TEXT    NOT NULL,
    duration_ms INTEGER NOT NULL,
    model_id    TEXT    NOT NULL,
    language    TEXT,
    inserted    INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS dictations_created_at ON dictations(created_at DESC);
PRAGMA user_version = 1;
";

impl History {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        Self::init(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> rusqlite::Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        // Deleted rows are overwritten instead of lingering in free pages.
        conn.pragma_update(None, "secure_delete", "ON")?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> rusqlite::Result<T> {
        let conn = self.conn.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&conn)
    }

    pub fn insert(&self, e: &NewEntry<'_>) -> rusqlite::Result<i64> {
        self.with(|c| {
            c.execute(
                "INSERT INTO dictations (created_at, text, raw_text, duration_ms, model_id, language, inserted)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![e.created_at, e.text, e.raw_text, e.duration_ms, e.model_id, e.language, e.inserted],
            )?;
            Ok(c.last_insert_rowid())
        })
    }

    /// Newest first. `query` filters case-insensitively by substring.
    pub fn list(&self, query: Option<&str>, limit: u32, offset: u32) -> rusqlite::Result<Vec<HistoryEntry>> {
        let pattern = query
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(|q| format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")));
        self.with(|c| {
            let mut stmt = c.prepare_cached(
                "SELECT id, created_at, text, duration_ms, model_id, language, inserted
                 FROM dictations
                 WHERE ?1 IS NULL OR text LIKE ?1 ESCAPE '\\'
                 ORDER BY created_at DESC, id DESC
                 LIMIT ?2 OFFSET ?3",
            )?;
            let rows = stmt.query_map(params![pattern, limit, offset], |r| {
                Ok(HistoryEntry {
                    id: r.get(0)?,
                    created_at: r.get(1)?,
                    text: r.get(2)?,
                    duration_ms: r.get(3)?,
                    model_id: r.get(4)?,
                    language: r.get(5)?,
                    inserted: r.get(6)?,
                })
            })?;
            rows.collect()
        })
    }

    pub fn delete(&self, id: i64) -> rusqlite::Result<()> {
        self.with(|c| c.execute("DELETE FROM dictations WHERE id = ?1", [id]).map(|_| ()))
    }

    pub fn clear(&self) -> rusqlite::Result<()> {
        self.with(|c| {
            c.execute("DELETE FROM dictations", [])?;
            c.execute_batch("VACUUM;")
        })
    }

    /// Deletes entries older than `cutoff_ms`. Returns how many were removed.
    pub fn prune_before(&self, cutoff_ms: i64) -> rusqlite::Result<usize> {
        self.with(|c| c.execute("DELETE FROM dictations WHERE created_at < ?1", [cutoff_ms]))
    }

    #[cfg(test)]
    pub fn count(&self) -> rusqlite::Result<i64> {
        self.with(|c| c.query_row("SELECT COUNT(*) FROM dictations", [], |r| r.get(0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(h: &History, at: i64, text: &str) -> i64 {
        h.insert(&NewEntry {
            created_at: at,
            text,
            raw_text: text,
            duration_ms: 1200,
            model_id: "whisper-small-en",
            language: Some("en"),
            inserted: true,
        })
        .unwrap()
    }

    #[test]
    fn insert_list_search_delete() {
        let h = History::in_memory().unwrap();
        add(&h, 1, "Hello world");
        let id = add(&h, 2, "Ship the Tauri build");
        add(&h, 3, "100% done_now");

        let all = h.list(None, 10, 0).unwrap();
        assert_eq!(all.iter().map(|e| e.created_at).collect::<Vec<_>>(), vec![3, 2, 1]);

        assert_eq!(h.list(Some("tauri"), 10, 0).unwrap().len(), 1);
        // LIKE wildcards in the query are treated literally.
        assert_eq!(h.list(Some("%"), 10, 0).unwrap().len(), 1);
        assert_eq!(h.list(Some("_"), 10, 0).unwrap().len(), 1);

        h.delete(id).unwrap();
        assert_eq!(h.count().unwrap(), 2);
        h.clear().unwrap();
        assert_eq!(h.count().unwrap(), 0);
    }

    #[test]
    fn prune_removes_only_old_entries() {
        let h = History::in_memory().unwrap();
        add(&h, 100, "old");
        add(&h, 200, "new");
        assert_eq!(h.prune_before(150).unwrap(), 1);
        assert_eq!(h.list(None, 10, 0).unwrap()[0].text, "new");
    }
}
