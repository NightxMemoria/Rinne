//! Keyword storage, matching and response cooldown.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use sqlx::SqlitePool;

use crate::error::Error;

pub const MAX_KEYWORD_CHARS: usize = 50;
pub const MAX_KEYWORDS: usize = 50;
pub const MAX_IMAGE_BYTES: u32 = 8 * 1024 * 1024;
const RESPONSE_COOLDOWN: Duration = Duration::from_secs(10);

/// Trims and lowercases a keyword. `None` if it is empty or too long.
pub fn normalize(keyword: &str) -> Option<String> {
    let keyword = keyword.trim().to_lowercase();
    (1..=MAX_KEYWORD_CHARS)
        .contains(&keyword.chars().count())
        .then_some(keyword)
}

/// The longest keyword that appears in the text as a whole word or phrase.
pub fn find_match<'a>(content: &str, keywords: &'a [String]) -> Option<&'a str> {
    let content = content.to_lowercase();
    keywords
        .iter()
        .filter(|k| contains_word(&content, k))
        .max_by_key(|k| k.len())
        .map(String::as_str)
}

fn contains_word(content: &str, word: &str) -> bool {
    let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    content.char_indices().any(|(start, _)| {
        content[start..].strip_prefix(word).is_some_and(|rest| {
            boundary(content[..start].chars().next_back()) && boundary(rest.chars().next())
        })
    })
}

/// Detects the image type from its first bytes, not from the uploaded name.
pub fn image_file_name(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image.png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image.jpg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image.gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image.webp"),
        _ => None,
    }
}

pub async fn keywords(db: &SqlitePool, guild_id: u64) -> Result<Vec<String>, Error> {
    Ok(
        sqlx::query_scalar(
            "SELECT keyword FROM keyword_images WHERE guild_id = ? ORDER BY keyword",
        )
        .bind(guild_id.cast_signed())
        .fetch_all(db)
        .await?,
    )
}

/// Adds a keyword or replaces its image.
pub async fn save(
    db: &SqlitePool,
    guild_id: u64,
    keyword: &str,
    file_name: &str,
    image: &[u8],
) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO keyword_images (guild_id, keyword, file_name, image) VALUES (?, ?, ?, ?)
         ON CONFLICT (guild_id, keyword) DO UPDATE SET
             file_name = excluded.file_name, image = excluded.image",
    )
    .bind(guild_id.cast_signed())
    .bind(keyword)
    .bind(file_name)
    .bind(image)
    .execute(db)
    .await?;
    Ok(())
}

/// Returns (file name, image bytes).
pub async fn image(
    db: &SqlitePool,
    guild_id: u64,
    keyword: &str,
) -> Result<Option<(String, Vec<u8>)>, Error> {
    Ok(sqlx::query_as(
        "SELECT file_name, image FROM keyword_images WHERE guild_id = ? AND keyword = ?",
    )
    .bind(guild_id.cast_signed())
    .bind(keyword)
    .fetch_optional(db)
    .await?)
}

/// Returns false if there was no such keyword.
pub async fn remove(db: &SqlitePool, guild_id: u64, keyword: &str) -> Result<bool, Error> {
    let result = sqlx::query("DELETE FROM keyword_images WHERE guild_id = ? AND keyword = ?")
        .bind(guild_id.cast_signed())
        .bind(keyword)
        .execute(db)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Stops one keyword from flooding a channel. Kept in memory only.
#[derive(Default)]
pub struct Cooldowns(Mutex<HashMap<(u64, String), Instant>>);

impl Cooldowns {
    pub fn try_use(&self, channel_id: u64, keyword: &str, now: Instant) -> bool {
        let mut used = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        used.retain(|_, at| now.duration_since(*at) < RESPONSE_COOLDOWN);
        let key = (channel_id, keyword.to_owned());
        if used.contains_key(&key) {
            return false;
        }
        used.insert(key, now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::tests::memory_db;

    #[test]
    fn matches_whole_words_ignoring_case() {
        let words = vec!["cat".to_owned(), "good night".to_owned()];
        assert_eq!(find_match("My CAT!", &words), Some("cat"));
        assert_eq!(find_match("good night, cat", &words), Some("good night"));
        assert_eq!(find_match("concatenate cats", &words), None);
        assert_eq!(find_match("concat then cat", &words), Some("cat"));
    }

    #[test]
    fn checks_keywords_and_image_types() {
        assert_eq!(normalize("  Hello "), Some("hello".to_owned()));
        assert_eq!(normalize("   "), None);
        assert_eq!(normalize(&"a".repeat(MAX_KEYWORD_CHARS + 1)), None);
        assert_eq!(image_file_name(b"GIF89a"), Some("image.gif"));
        assert_eq!(image_file_name(b"<html>"), None);
    }

    #[test]
    fn cooldown_is_per_channel_and_expires() {
        let cooldowns = Cooldowns::default();
        let start = Instant::now();
        assert!(cooldowns.try_use(1, "cat", start));
        assert!(!cooldowns.try_use(1, "cat", start));
        assert!(cooldowns.try_use(2, "cat", start));
        assert!(cooldowns.try_use(1, "cat", start + RESPONSE_COOLDOWN));
    }

    #[tokio::test]
    async fn saves_replaces_and_removes() {
        let db = memory_db().await;
        save(&db, 1, "cat", "image.png", b"a").await.unwrap();
        save(&db, 1, "cat", "image.gif", b"b").await.unwrap();
        assert_eq!(keywords(&db, 1).await.unwrap(), ["cat"]);
        assert!(keywords(&db, 2).await.unwrap().is_empty());
        let stored = image(&db, 1, "cat").await.unwrap();
        assert_eq!(stored, Some(("image.gif".to_owned(), b"b".to_vec())));
        assert!(remove(&db, 1, "cat").await.unwrap());
        assert!(!remove(&db, 1, "cat").await.unwrap());
    }
}
