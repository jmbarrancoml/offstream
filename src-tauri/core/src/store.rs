//! What the app remembers: the queue, the library and the settings, in one SQLite file.

use crate::types::{Follow, Item, Job, Settings};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

pub type Result<T> = rusqlite::Result<T>;

/// Who has seen the videos that you downloaded yourself. They stay written after you delete the file.
pub const ME: &str = "me";

pub struct Store(Mutex<Connection>);

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    fn prepare(db: Connection) -> Result<Self> {
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS jobs (id TEXT PRIMARY KEY, place INTEGER NOT NULL, body TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS library (id TEXT PRIMARY KEY, finished INTEGER NOT NULL, body TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS notes (name TEXT PRIMARY KEY, body TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS follows (id TEXT PRIMARY KEY, body TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS seen (who TEXT NOT NULL, key TEXT NOT NULL, PRIMARY KEY (who, key)) WITHOUT ROWID;",
        )?;
        Ok(Self(Mutex::new(db)))
    }

    fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// Saves the whole queue, in its order.
    pub fn save_jobs(&self, jobs: &[Job]) -> Result<()> {
        let mut db = self.db();
        let all = db.transaction()?;
        all.execute("DELETE FROM jobs", [])?;
        for (place, job) in jobs.iter().filter(|job| !job.choice.private).enumerate() {
            all.execute("INSERT INTO jobs VALUES (?1, ?2, ?3)", params![job.id, place as i64, write(job)])?;
        }
        all.commit()
    }

    pub fn jobs(&self) -> Result<Vec<Job>> {
        self.list("SELECT body FROM jobs ORDER BY place")
    }

    pub fn save_item(&self, item: &Item) -> Result<()> {
        self.db().execute("INSERT OR REPLACE INTO library VALUES (?1, ?2, ?3)", params![item.id, item.finished as i64, write(item)])?;
        Ok(())
    }

    pub fn remove_item(&self, id: &str) -> Result<()> {
        self.db().execute("DELETE FROM library WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn library(&self) -> Result<Vec<Item>> {
        self.list("SELECT body FROM library ORDER BY finished DESC, rowid DESC")
    }

    pub fn save_follow(&self, follow: &Follow) -> Result<()> {
        // An update keeps its row, and with it its place in the list.
        self.db().execute("INSERT INTO follows VALUES (?1, ?2) ON CONFLICT (id) DO UPDATE SET body = excluded.body", params![follow.id, write(follow)])?;
        Ok(())
    }

    pub fn remove_follow(&self, id: &str) -> Result<()> {
        self.db().execute("DELETE FROM follows WHERE id = ?1", [id])?;
        self.db().execute("DELETE FROM seen WHERE who = ?1", [id])?;
        Ok(())
    }

    pub fn follows(&self) -> Result<Vec<Follow>> {
        self.list("SELECT body FROM follows ORDER BY rowid")
    }

    /// Writes down that someone knows some videos: a channel that you follow, or `ME` for what you downloaded.
    pub fn see(&self, who: &str, keys: impl IntoIterator<Item = String>) -> Result<()> {
        let mut db = self.db();
        let all = db.transaction()?;
        for key in keys {
            all.execute("INSERT OR IGNORE INTO seen VALUES (?1, ?2)", params![who, key])?;
        }
        all.commit()
    }

    pub fn seen(&self, who: &str) -> Result<HashSet<String>> {
        let db = self.db();
        let mut rows = db.prepare("SELECT key FROM seen WHERE who = ?1")?;
        rows.query_map([who], |row| row.get(0))?.collect()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.note("settings", settings)
    }

    pub fn settings(&self) -> Settings {
        self.read_note("settings").unwrap_or_default()
    }

    pub fn note<T: Serialize>(&self, name: &str, value: &T) -> Result<()> {
        self.db().execute("INSERT OR REPLACE INTO notes VALUES (?1, ?2)", params![name, write(value)])?;
        Ok(())
    }

    pub fn read_note<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let body: String = self.db().query_row("SELECT body FROM notes WHERE name = ?1", [name], |row| row.get(0)).optional().ok()??;
        serde_json::from_str(&body).ok()
    }

    /// Rows that an older version wrote and this one can't read are left out, not lost.
    fn list<T: DeserializeOwned>(&self, query: &str) -> Result<Vec<T>> {
        let db = self.db();
        let mut rows = db.prepare(query)?;
        let bodies = rows.query_map([], |row| row.get::<_, String>(0))?.collect::<Result<Vec<_>>>()?;
        Ok(bodies.iter().filter_map(|body| serde_json::from_str(body).ok()).collect())
    }
}

fn write<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("our own types always become JSON")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_setting_keeps_the_ones_you_had() {
        let store = Store::prepare(Connection::open_in_memory().unwrap()).unwrap();
        assert_eq!(store.settings(), Settings::default());
        store.note("settings", &serde_json::json!({ "parallel": 5 })).unwrap();
        assert_eq!(store.settings(), Settings { parallel: 5, ..Settings::default() });
    }
}
