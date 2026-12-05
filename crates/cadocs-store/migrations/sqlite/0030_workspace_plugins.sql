-- Content plugins a workspace offers, and each member's choice about them (ADR 0034).
CREATE TABLE workspace_plugins (
    workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    plugin_id    TEXT NOT NULL,                -- manifest id: plugins live on disk, not here
    created_at   BIGINT NOT NULL,
    PRIMARY KEY (workspace_id, plugin_id)
) WITHOUT ROWID;

-- No row: the manifest's default applies. Withdrawing the plugin or leaving drops the choice.
CREATE TABLE member_plugins (
    workspace_id TEXT NOT NULL,
    plugin_id    TEXT NOT NULL,
    user_id      TEXT NOT NULL,
    enabled      SMALLINT NOT NULL CHECK (enabled IN (0, 1)),
    updated_at   BIGINT NOT NULL,
    PRIMARY KEY (workspace_id, plugin_id, user_id),
    FOREIGN KEY (workspace_id, plugin_id) REFERENCES workspace_plugins ON DELETE CASCADE,
    FOREIGN KEY (workspace_id, user_id) REFERENCES workspace_members ON DELETE CASCADE
) WITHOUT ROWID;
