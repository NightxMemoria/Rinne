CREATE TABLE keyword_reactions (
    guild_id  INTEGER NOT NULL,
    keyword   TEXT    NOT NULL COLLATE NOCASE CHECK (length(keyword) > 0),
    emoji     TEXT    NOT NULL,
    PRIMARY KEY (guild_id, keyword)
);
