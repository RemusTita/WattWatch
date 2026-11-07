// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Opens the database with WAL journaling and foreign keys on, then runs the
//! embedded migrations from `backend/migrations`.
//! See <https://docs.rs/sqlx/latest/sqlx/sqlite/struct.SqliteConnectOptions.html>.

use std::path::Path;
use std::time::Duration;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

pub type Db = SqlitePool;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// Opens (creating if needed) the database file and migrates it.
pub async fn connect(path: &Path) -> Result<Db, sqlx::Error> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(sqlx::Error::Io)?;
    }
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await?;
    MIGRATOR.run(&pool).await?;
    Ok(pool)
}

/// A private in-memory database for tests. One connection that never closes,
/// because each in-memory connection is a separate database.
#[cfg(test)]
pub async fn connect_memory() -> Result<Db, sqlx::Error> {
    use std::str::FromStr;
    let options = SqliteConnectOptions::from_str("sqlite::memory:")?.foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect_with(options)
        .await?;
    MIGRATOR.run(&pool).await?;
    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn file_database_uses_wal_and_foreign_keys() {
        let dir = std::env::temp_dir().join(format!("ww-db-{}", std::process::id()));
        let db = connect(&dir.join("test.db")).await.unwrap();
        let mode: String = sqlx::query_scalar("PRAGMA journal_mode")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(mode, "wal");
        let fk: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(fk, 1);
        db.close().await;
        // Re-opening runs the migrator again without error.
        connect(&dir.join("test.db")).await.unwrap().close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
