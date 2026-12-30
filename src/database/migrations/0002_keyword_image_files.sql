-- Store the image itself: Discord attachment links expire.
-- The old table was never written to (there were no commands for it yet).
DROP TABLE keyword_images;

CREATE TABLE keyword_images (
    guild_id   INTEGER NOT NULL,
    keyword    TEXT    NOT NULL COLLATE NOCASE CHECK (length(keyword) > 0),
    file_name  TEXT    NOT NULL,
    image      BLOB    NOT NULL,
    PRIMARY KEY (guild_id, keyword)
);
