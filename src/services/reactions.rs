//! Keyword to emoji reaction storage. Matching is shared with image responses.

use sqlx::SqlitePool;

use crate::error::Error;

/// Accepts a custom emoji (`<:name:id>` or `<a:name:id>`) or a standard Unicode emoji.
pub fn is_valid_emoji(value: &str) -> bool {
    if let Some(inner) = value.strip_prefix('<').and_then(|v| v.strip_suffix('>')) {
        let parts: Vec<&str> = inner.split(':').collect();
        return matches!(parts.as_slice(), ["" | "a", name, id]
            if !name.is_empty() && id.parse::<u64>().is_ok_and(|id| id > 0));
    }
    // A rough check: Discord has the final say when the bot reacts.
    !value.is_ascii() && value.chars().count() <= 8 && !value.chars().any(char::is_alphabetic)
}

/// All (keyword, emoji) pairs of a server.
pub async fn all(db: &SqlitePool, guild_id: u64) -> Result<Vec<(String, String)>, Error> {
    Ok(sqlx::query_as(
        "SELECT keyword, emoji FROM keyword_reactions WHERE guild_id = ? ORDER BY keyword",
    )
    .bind(guild_id.cast_signed())
    .fetch_all(db)
    .await?)
}

/// Adds a keyword or replaces its emoji.
pub async fn save(db: &SqlitePool, guild_id: u64, keyword: &str, emoji: &str) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO keyword_reactions (guild_id, keyword, emoji) VALUES (?, ?, ?)
         ON CONFLICT (guild_id, keyword) DO UPDATE SET emoji = excluded.emoji",
    )
    .bind(guild_id.cast_signed())
    .bind(keyword)
    .bind(emoji)
    .execute(db)
    .await?;
    Ok(())
}

/// Returns false if there was no such keyword.
pub async fn remove(db: &SqlitePool, guild_id: u64, keyword: &str) -> Result<bool, Error> {
    let result = sqlx::query("DELETE FROM keyword_reactions WHERE guild_id = ? AND keyword = ?")
        .bind(guild_id.cast_signed())
        .bind(keyword)
        .execute(db)
        .await?;
    Ok(result.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::tests::memory_db;

    #[test]
    fn validates_emoji() {
        for good in ["<:sleepy:123>", "<a:wave:456>", "😴", "👍🏽"] {
            assert!(is_valid_emoji(good), "{good}");
        }
        for bad in ["", "sleepy", ":sleepy:", "<:sleepy:abc>", "<@123>", "ねこ"] {
            assert!(!is_valid_emoji(bad), "{bad}");
        }
    }

    #[tokio::test]
    async fn saves_replaces_and_removes() {
        let db = memory_db().await;
        save(&db, 1, "gn", "😴").await.unwrap();
        save(&db, 1, "gn", "🌙").await.unwrap();
        assert_eq!(all(&db, 1).await.unwrap(), [("gn".into(), "🌙".into())]);
        assert!(all(&db, 2).await.unwrap().is_empty());
        assert!(remove(&db, 1, "gn").await.unwrap());
        assert!(!remove(&db, 1, "gn").await.unwrap());
    }
}
