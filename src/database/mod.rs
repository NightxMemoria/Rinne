//! SQLite connection and migrations.

use std::{path::Path, str::FromStr, time::Duration};

use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};

use crate::error::Error;

/// Opens (creating if needed) the database and applies pending migrations.
pub async fn connect(url: &str) -> Result<SqlitePool, Error> {
    let options = SqliteConnectOptions::from_str(url)?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5));

    // SQLite creates the file, but not the folder it lives in.
    if let Some(dir) = options.get_filename().parent()
        && dir != Path::new("")
    {
        tokio::fs::create_dir_all(dir)
            .await
            .map_err(sqlx::Error::Io)?;
    }

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;
    migrate(&pool).await?;
    Ok(pool)
}

async fn migrate(pool: &SqlitePool) -> Result<(), Error> {
    sqlx::migrate!("src/database/migrations").run(pool).await?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// One connection only: each in-memory connection is a separate database.
    pub(crate) async fn memory_db() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        migrate(&pool).await.unwrap();
        pool
    }

    #[tokio::test]
    async fn migrations_create_tables_and_can_rerun() {
        let pool = memory_db().await;
        migrate(&pool).await.unwrap();

        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN
             ('users', 'guild_config', 'member_xp', 'keyword_images',
              'moderation_logs', 'warnings')",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(count, 6);
    }

    #[tokio::test]
    async fn xp_is_tracked_per_server() {
        let pool = memory_db().await;
        for (guild, xp) in [(1_i64, 10_i64), (2, 50)] {
            sqlx::query("INSERT INTO member_xp (guild_id, user_id, xp) VALUES (?, ?, ?)")
                .bind(guild)
                .bind(7_i64)
                .bind(xp)
                .execute(&pool)
                .await
                .unwrap();
        }

        let xp: i64 =
            sqlx::query_scalar("SELECT xp FROM member_xp WHERE guild_id = ? AND user_id = ?")
                .bind(1_i64)
                .bind(7_i64)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(xp, 10);
    }

    #[tokio::test]
    async fn keywords_are_unique_ignoring_case() {
        let pool = memory_db().await;
        let insert = "INSERT INTO keyword_images (guild_id, keyword, file_name, image)
             VALUES (1, ?, 'f', x'00')";
        sqlx::query(insert)
            .bind("cat")
            .execute(&pool)
            .await
            .unwrap();
        assert!(
            sqlx::query(insert)
                .bind("CAT")
                .execute(&pool)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn connect_creates_missing_folder_and_file() {
        let dir = std::env::temp_dir().join(format!("bot-db-test-{}", std::process::id()));
        let file = dir.join("nested").join("bot.db");
        let pool = connect(&format!("sqlite://{}", file.display()))
            .await
            .unwrap();
        assert!(file.exists());
        pool.close().await;
        std::fs::remove_dir_all(dir).unwrap();
    }
}
