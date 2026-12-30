-- Discord IDs are stored as INTEGER (they fit in a signed 64-bit value).
-- Timestamps are Unix seconds.

CREATE TABLE users (
    user_id    INTEGER PRIMARY KEY,
    first_seen INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE TABLE guild_config (
    guild_id             INTEGER PRIMARY KEY,
    xp_min               INTEGER NOT NULL DEFAULT 15 CHECK (xp_min >= 0),
    xp_max               INTEGER NOT NULL DEFAULT 25,
    xp_cooldown_secs     INTEGER NOT NULL DEFAULT 60 CHECK (xp_cooldown_secs >= 0),
    level_up_channel_id  INTEGER,
    mod_log_channel_id   INTEGER,
    CHECK (xp_max >= xp_min)
);

CREATE TABLE member_xp (
    guild_id     INTEGER NOT NULL,
    user_id      INTEGER NOT NULL,
    xp           INTEGER NOT NULL DEFAULT 0 CHECK (xp >= 0),
    level        INTEGER NOT NULL DEFAULT 0 CHECK (level >= 0),
    last_xp_at   INTEGER,
    PRIMARY KEY (guild_id, user_id)
);
CREATE INDEX member_xp_leaderboard ON member_xp (guild_id, xp DESC);

CREATE TABLE keyword_images (
    guild_id   INTEGER NOT NULL,
    keyword    TEXT    NOT NULL COLLATE NOCASE CHECK (length(keyword) > 0),
    image_url  TEXT    NOT NULL,
    PRIMARY KEY (guild_id, keyword)
);

CREATE TABLE moderation_logs (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    guild_id      INTEGER NOT NULL,
    moderator_id  INTEGER NOT NULL,
    target_id     INTEGER NOT NULL,
    action        TEXT    NOT NULL,
    reason        TEXT    NOT NULL,
    created_at    INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE INDEX moderation_logs_target ON moderation_logs (guild_id, target_id);

CREATE TABLE warnings (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    guild_id      INTEGER NOT NULL,
    user_id       INTEGER NOT NULL,
    moderator_id  INTEGER NOT NULL,
    reason        TEXT    NOT NULL,
    created_at    INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE INDEX warnings_user ON warnings (guild_id, user_id);
