//! Moderation logs and warnings.

use sqlx::SqlitePool;

use crate::{
    error::Error,
    models::moderation::{Action, Entry},
};

pub const MAX_REASON_CHARS: usize = 400;

/// Trims a reason. `None` if empty or too long.
pub fn clean_reason(reason: &str) -> Option<&str> {
    let reason = reason.trim();
    (1..=MAX_REASON_CHARS)
        .contains(&reason.chars().count())
        .then_some(reason)
}

/// Writes the log entry, plus a warning row for warnings, in one transaction.
pub async fn record(db: &SqlitePool, entry: &Entry<'_>) -> Result<(), Error> {
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO moderation_logs (guild_id, moderator_id, target_id, action, reason)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(entry.guild_id.cast_signed())
    .bind(entry.moderator_id.cast_signed())
    .bind(entry.target_id.cast_signed())
    .bind(entry.action.name())
    .bind(entry.reason)
    .execute(&mut *tx)
    .await?;
    if entry.action == Action::Warn {
        sqlx::query(
            "INSERT INTO warnings (guild_id, user_id, moderator_id, reason) VALUES (?, ?, ?, ?)",
        )
        .bind(entry.guild_id.cast_signed())
        .bind(entry.target_id.cast_signed())
        .bind(entry.moderator_id.cast_signed())
        .bind(entry.reason)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Total warnings, and the newest ten as (reason, Unix time).
pub async fn warnings(
    db: &SqlitePool,
    guild_id: u64,
    user_id: u64,
) -> Result<(i64, Vec<(String, i64)>), Error> {
    let total =
        sqlx::query_scalar("SELECT COUNT(*) FROM warnings WHERE guild_id = ? AND user_id = ?")
            .bind(guild_id.cast_signed())
            .bind(user_id.cast_signed())
            .fetch_one(db)
            .await?;
    let recent = sqlx::query_as(
        "SELECT reason, created_at FROM warnings
         WHERE guild_id = ? AND user_id = ? ORDER BY id DESC LIMIT 10",
    )
    .bind(guild_id.cast_signed())
    .bind(user_id.cast_signed())
    .fetch_all(db)
    .await?;
    Ok((total, recent))
}

pub async fn log_channel(db: &SqlitePool, guild_id: u64) -> Result<Option<u64>, Error> {
    let id: Option<Option<i64>> =
        sqlx::query_scalar("SELECT mod_log_channel_id FROM guild_config WHERE guild_id = ?")
            .bind(guild_id.cast_signed())
            .fetch_optional(db)
            .await?;
    Ok(id.flatten().map(i64::cast_unsigned))
}

pub async fn set_log_channel(db: &SqlitePool, guild_id: u64, channel_id: u64) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, mod_log_channel_id) VALUES (?, ?)
         ON CONFLICT (guild_id) DO UPDATE SET mod_log_channel_id = excluded.mod_log_channel_id",
    )
    .bind(guild_id.cast_signed())
    .bind(channel_id.cast_signed())
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::tests::memory_db;

    #[tokio::test]
    async fn warnings_are_stored_and_logged() {
        let db = memory_db().await;
        let mut entry = Entry {
            guild_id: 1,
            moderator_id: 2,
            target_id: 3,
            action: Action::Warn,
            reason: "spam",
        };
        record(&db, &entry).await.unwrap();
        entry.action = Action::Kick;
        record(&db, &entry).await.unwrap();

        let (total, recent) = warnings(&db, 1, 3).await.unwrap();
        assert_eq!((total, recent[0].0.as_str()), (1, "spam"));
        let logged: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM moderation_logs")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(logged, 2);
    }

    #[tokio::test]
    async fn log_channel_is_saved() {
        let db = memory_db().await;
        assert_eq!(log_channel(&db, 1).await.unwrap(), None);
        set_log_channel(&db, 1, 5).await.unwrap();
        assert_eq!(log_channel(&db, 1).await.unwrap(), Some(5));
    }

    #[test]
    fn reasons_are_validated() {
        assert_eq!(clean_reason("  spam "), Some("spam"));
        assert_eq!(clean_reason("   "), None);
        assert_eq!(clean_reason(&"a".repeat(MAX_REASON_CHARS + 1)), None);
    }
}
