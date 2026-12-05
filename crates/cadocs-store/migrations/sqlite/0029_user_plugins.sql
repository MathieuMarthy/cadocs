-- A user's choice about a user plugin (ADR 0034). No row: the manifest's default applies.
CREATE TABLE user_plugins (
    user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    plugin_id  TEXT NOT NULL,                -- manifest id: plugins live on disk, not here
    enabled    SMALLINT NOT NULL CHECK (enabled IN (0, 1)),
    updated_at BIGINT NOT NULL,
    PRIMARY KEY (user_id, plugin_id)
) WITHOUT ROWID;
