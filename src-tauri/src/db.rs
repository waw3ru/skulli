use rusqlite::{Connection, OptionalExtension, Result as SqlResult};
use std::path::Path;
use std::sync::{Arc, Mutex};

pub struct Db {
    pub conn: Arc<Mutex<Connection>>,
}

impl Clone for Db {
    fn clone(&self) -> Self {
        Db { conn: Arc::clone(&self.conn) }
    }
}

const MIGRATIONS: &[(&str, &str)] = &[
    (
        "001_init",
        include_str!("../migrations/001_init.sql"),
    ),
];

impl Db {
    pub fn open<P: AsRef<Path>>(path: P) -> SqlResult<Self> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Self::migrate(&conn)?;
        Ok(Db { conn: Mutex::new(conn) })
    }

    fn migrate(conn: &Connection) -> SqlResult<()> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version TEXT PRIMARY KEY,
                applied_at TEXT NOT NULL DEFAULT (datetime('now'))
            );",
        )?;

        for (version, sql) in MIGRATIONS {
            let applied: Option<String> = conn.query_row(
                "SELECT version FROM schema_migrations WHERE version = ?1",
                [version],
                OptionalExtension::optional,
            )?;
            if applied.is_some() {
                continue;
            }
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.execute(
                "INSERT INTO schema_migrations (version) VALUES (?1)",
                [version],
            )?;
            tx.commit()?;
        }
        Ok(())
    }

    pub fn conn_lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().expect("db lock poisoned")
    }
}

pub fn default_data_dir() -> std::io::Result<std::path::PathBuf> {
    dirs::data_dir()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no data dir"))
        .map(|d| d.join("Skulli"))
}

pub fn default_db_path() -> std::io::Result<std::path::PathBuf> {
    let d = default_data_dir()?;
    std::fs::create_dir_all(&d)?;
    Ok(d.join("skulli.db"))
}
