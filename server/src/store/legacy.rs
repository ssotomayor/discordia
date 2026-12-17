//! A data folder from before the rename holds `discordia.db`. It is copied to
//! `gromi.db` once, checked, and left where it was.

use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};

pub const LEGACY_DB_FILE: &str = "discordia.db";

#[derive(Debug, PartialEq, Eq)]
pub enum Adopted {
    Nothing,
    Copied { tables: usize, rows: i64 },
}

pub async fn adopt(data_dir: &Path) -> Result<Adopted, String> {
    let new = data_dir.join(super::DB_FILE);
    let old = data_dir.join(LEGACY_DB_FILE);
    if new.exists() || !old.is_file() {
        return Ok(Adopted::Nothing);
    }
    let partial = data_dir.join(format!(
        "{}.partial-{}",
        super::DB_FILE,
        uuid::Uuid::new_v4()
    ));
    let outcome = copy_checked(&old, &partial).await;
    let outcome = match outcome {
        Ok(counted) => std::fs::rename(&partial, &new)
            .map(|()| counted)
            .map_err(|e| format!("could not move the copy into place: {e}")),
        Err(e) => Err(e),
    };
    if outcome.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    let (tables, rows) = outcome?;
    tracing::info!(from = %old.display(), to = %new.display(), tables, rows, "copied the Discordia database");
    Ok(Adopted::Copied { tables, rows })
}

async fn copy_checked(old: &Path, partial: &Path) -> Result<(usize, i64), String> {
    let source = connect(old).await?;
    // A snapshot through SQLite, so what still sits in the old WAL comes along.
    sqlx::query("VACUUM INTO ?")
        .bind(partial.to_string_lossy().into_owned())
        .execute(&source)
        .await
        .map_err(|e| format!("could not copy {}: {e}", old.display()))?;
    let copy = connect(partial).await?;
    let check: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&copy)
        .await
        .map_err(|e| e.to_string())?;
    if check != "ok" {
        return Err(format!("the copy failed its integrity check: {check}"));
    }
    let before = counts(&source).await?;
    let after = counts(&copy).await?;
    source.close().await;
    copy.close().await;
    if before != after {
        return Err("the copy's rows differ from the original's".into());
    }
    Ok((before.len(), before.iter().map(|(_, n)| n).sum()))
}

async fn connect(path: &Path) -> Result<SqlitePool, String> {
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(SqliteConnectOptions::new().filename(path).read_only(true))
        .await
        .map_err(|e| format!("could not open {}: {e}", path.display()))
}

async fn counts(pool: &SqlitePool) -> Result<Vec<(String, i64)>, String> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(tables.len());
    for table in tables {
        let row = sqlx::query(&format!(
            "SELECT COUNT(*) FROM \"{}\"",
            table.replace('"', "\"\"")
        ))
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
        out.push((table, row.get::<i64, _>(0)));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{DB_FILE, Store};

    async fn discordia_db(dir: &Path) {
        let store = Store::open(&dir.join(LEGACY_DB_FILE)).await.unwrap();
        sqlx::query("CREATE TABLE notes (body TEXT)")
            .execute(&store.pool)
            .await
            .unwrap();
        for body in ["one", "two", "three"] {
            sqlx::query("INSERT INTO notes VALUES (?)")
                .bind(body)
                .execute(&store.pool)
                .await
                .unwrap();
        }
        // Left open: the rows may still be in the WAL, as on a server that was killed.
        std::mem::forget(store);
    }

    async fn notes(dir: &Path) -> i64 {
        let pool = connect(&dir.join(DB_FILE)).await.unwrap();
        sqlx::query_scalar("SELECT COUNT(*) FROM notes")
            .fetch_one(&pool)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_discordia_database_is_copied_checked_and_left_in_place() {
        let dir = tempfile::tempdir().unwrap();
        discordia_db(dir.path()).await;
        assert!(matches!(
            adopt(dir.path()).await,
            Ok(Adopted::Copied { .. })
        ));
        assert_eq!(notes(dir.path()).await, 3);
        assert!(dir.path().join(LEGACY_DB_FILE).is_file());
        let leftovers = std::fs::read_dir(dir.path())
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .contains(".partial-")
            })
            .count();
        assert_eq!(leftovers, 0);
    }

    #[tokio::test]
    async fn a_second_run_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        discordia_db(dir.path()).await;
        adopt(dir.path()).await.unwrap();
        let store = Store::open_in(dir.path()).await.unwrap();
        sqlx::query("INSERT INTO notes VALUES ('four')")
            .execute(&store.pool)
            .await
            .unwrap();
        store.pool.close().await;
        assert_eq!(adopt(dir.path()).await, Ok(Adopted::Nothing));
        assert_eq!(
            notes(dir.path()).await,
            4,
            "the Gromi database must not be overwritten"
        );
    }

    #[tokio::test]
    async fn a_fresh_folder_gets_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(adopt(dir.path()).await, Ok(Adopted::Nothing));
        assert!(!dir.path().join(DB_FILE).exists());
    }

    #[tokio::test]
    async fn opening_the_folder_brings_the_old_guilds() {
        let dir = tempfile::tempdir().unwrap();
        discordia_db(dir.path()).await;
        Store::open_in(dir.path()).await.unwrap();
        assert_eq!(notes(dir.path()).await, 3);
    }
}
