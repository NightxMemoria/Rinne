//! Level math and XP storage.

use sqlx::SqlitePool;

use crate::{
    error::Error,
    models::{server::XpConfig, user::MemberXp},
};

/// XP needed to go from `level` to the next one.
pub fn xp_to_next(level: i64) -> i64 {
    5 * level * level + 50 * level + 100
}

/// The level reached with a total amount of XP.
pub fn level_for(total_xp: i64) -> i64 {
    let mut level = 0;
    let mut remaining = total_xp;
    while remaining >= xp_to_next(level) {
        remaining -= xp_to_next(level);
        level += 1;
    }
    level
}

/// Reads a member's progress. Does not create a row.
pub async fn get_member(db: &SqlitePool, guild_id: u64, user_id: u64) -> Result<MemberXp, Error> {
    let row: Option<(i64, i64)> =
        sqlx::query_as("SELECT xp, level FROM member_xp WHERE guild_id = ? AND user_id = ?")
            .bind(guild_id.cast_signed())
            .bind(user_id.cast_signed())
            .fetch_optional(db)
            .await?;
    Ok(row.map_or_else(MemberXp::default, |(xp, level)| MemberXp { xp, level }))
}

/// Adds XP unless the member is on cooldown. Returns the new level on a level-up.
/// `now` is in Unix seconds.
pub async fn award(
    db: &SqlitePool,
    guild_id: u64,
    user_id: u64,
    amount: i64,
    cooldown_secs: i64,
    now: i64,
) -> Result<Option<i64>, Error> {
    let (guild_id, user_id) = (guild_id.cast_signed(), user_id.cast_signed());

    // The cooldown check is part of the write, so two quick messages cannot both pass.
    let row: Option<(i64, i64)> = sqlx::query_as(
        "INSERT INTO member_xp (guild_id, user_id, xp, last_xp_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (guild_id, user_id) DO UPDATE
         SET xp = member_xp.xp + excluded.xp, last_xp_at = excluded.last_xp_at
         WHERE member_xp.last_xp_at IS NULL
            OR excluded.last_xp_at - member_xp.last_xp_at >= ?5
         RETURNING xp, level",
    )
    .bind(guild_id)
    .bind(user_id)
    .bind(amount)
    .bind(now)
    .bind(cooldown_secs)
    .fetch_optional(db)
    .await?;

    let Some((xp, level)) = row else {
        return Ok(None);
    };
    sqlx::query("INSERT OR IGNORE INTO users (user_id) VALUES (?)")
        .bind(user_id)
        .execute(db)
        .await?;
    let new_level = level_for(xp);
    if new_level <= level {
        return Ok(None);
    }
    // `level < ?` makes sure a level-up is announced only once.
    let updated = sqlx::query(
        "UPDATE member_xp SET level = ?1 WHERE guild_id = ?2 AND user_id = ?3 AND level < ?1",
    )
    .bind(new_level)
    .bind(guild_id)
    .bind(user_id)
    .execute(db)
    .await?;
    Ok((updated.rows_affected() > 0).then_some(new_level))
}

/// The server's settings, or the defaults if none were saved.
pub async fn get_config(db: &SqlitePool, guild_id: u64) -> Result<XpConfig, Error> {
    let row: Option<(i64, i64, i64, Option<i64>)> = sqlx::query_as(
        "SELECT xp_min, xp_max, xp_cooldown_secs, level_up_channel_id
         FROM guild_config WHERE guild_id = ?",
    )
    .bind(guild_id.cast_signed())
    .fetch_optional(db)
    .await?;
    Ok(row.map_or_else(
        XpConfig::default,
        |(xp_min, xp_max, cooldown_secs, level_up_channel_id)| XpConfig {
            xp_min,
            xp_max,
            cooldown_secs,
            level_up_channel_id,
        },
    ))
}

pub async fn set_config(db: &SqlitePool, guild_id: u64, config: XpConfig) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO guild_config
             (guild_id, xp_min, xp_max, xp_cooldown_secs, level_up_channel_id)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT (guild_id) DO UPDATE SET
             xp_min = excluded.xp_min,
             xp_max = excluded.xp_max,
             xp_cooldown_secs = excluded.xp_cooldown_secs,
             level_up_channel_id = excluded.level_up_channel_id",
    )
    .bind(guild_id.cast_signed())
    .bind(config.xp_min)
    .bind(config.xp_max)
    .bind(config.cooldown_secs)
    .bind(config.level_up_channel_id)
    .execute(db)
    .await?;
    Ok(())
}

/// The top members of a server as (user ID, progress), highest XP first.
pub async fn leaderboard(
    db: &SqlitePool,
    guild_id: u64,
    limit: i64,
) -> Result<Vec<(u64, MemberXp)>, Error> {
    let rows: Vec<(i64, i64, i64)> = sqlx::query_as(
        "SELECT user_id, xp, level FROM member_xp
         WHERE guild_id = ? ORDER BY xp DESC, user_id LIMIT ?",
    )
    .bind(guild_id.cast_signed())
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, xp, level)| (id.cast_unsigned(), MemberXp { xp, level }))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::tests::memory_db;

    #[test]
    fn levels_change_exactly_at_the_thresholds() {
        assert_eq!(level_for(0), 0);
        assert_eq!(level_for(99), 0);
        assert_eq!(level_for(100), 1);
        assert_eq!(level_for(254), 1);
        assert_eq!(level_for(255), 2);
    }

    #[tokio::test]
    async fn cooldown_blocks_spam() {
        let db = memory_db().await;
        award(&db, 1, 2, 20, 60, 1000).await.unwrap();
        award(&db, 1, 2, 20, 60, 1059).await.unwrap();
        assert_eq!(get_member(&db, 1, 2).await.unwrap().xp, 20);
        award(&db, 1, 2, 20, 60, 1060).await.unwrap();
        assert_eq!(get_member(&db, 1, 2).await.unwrap().xp, 40);
    }

    #[tokio::test]
    async fn level_up_is_reported_once() {
        let db = memory_db().await;
        assert_eq!(award(&db, 1, 2, 90, 0, 1).await.unwrap(), None);
        assert_eq!(award(&db, 1, 2, 10, 0, 2).await.unwrap(), Some(1));
        assert_eq!(award(&db, 1, 2, 10, 0, 3).await.unwrap(), None);
    }

    #[tokio::test]
    async fn config_defaults_then_saves() {
        let db = memory_db().await;
        assert_eq!(get_config(&db, 1).await.unwrap(), XpConfig::default());
        let custom = XpConfig {
            xp_min: 1,
            xp_max: 2,
            cooldown_secs: 3,
            level_up_channel_id: Some(4),
        };
        set_config(&db, 1, custom).await.unwrap();
        assert_eq!(get_config(&db, 1).await.unwrap(), custom);
    }

    #[tokio::test]
    async fn leaderboard_is_sorted_and_per_server() {
        let db = memory_db().await;
        for (guild, user, xp) in [(1, 10, 5), (1, 11, 50), (2, 12, 500)] {
            award(&db, guild, user, xp, 0, 1).await.unwrap();
        }
        let ids: Vec<u64> = leaderboard(&db, 1, 10)
            .await
            .unwrap()
            .iter()
            .map(|(id, _)| *id)
            .collect();
        assert_eq!(ids, [11, 10]);
    }

    #[tokio::test]
    async fn unknown_member_starts_at_zero() {
        let db = memory_db().await;
        assert_eq!(get_member(&db, 1, 2).await.unwrap(), MemberXp::default());
    }
}
