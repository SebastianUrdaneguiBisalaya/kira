//! Schema versions. The version is kept in SQLite's `user_version`.
//!
//! Released migrations are never edited; add a new one instead.

use rusqlite::Connection;

use crate::{Error, Result};

const MIGRATIONS: &[&str] = &[
    // 1: projects, sessions and messages.
    "CREATE TABLE projects (
        id          TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
        name        TEXT NOT NULL,
        path        TEXT NOT NULL UNIQUE,
        created_at  INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
    );
    CREATE TABLE sessions (
        id              TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
        project_id      TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        title           TEXT NOT NULL,
        provider        TEXT NOT NULL,
        model           TEXT NOT NULL,
        permission_mode TEXT NOT NULL,
        state           TEXT NOT NULL,
        working_dir     TEXT NOT NULL,
        resume_token    TEXT,
        created_at      INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
        updated_at      INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
    );
    CREATE INDEX sessions_recent ON sessions(updated_at DESC, id DESC);
    CREATE INDEX sessions_by_project ON sessions(project_id, updated_at DESC, id DESC);
    CREATE TABLE messages (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        session_id  TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
        role        TEXT NOT NULL,
        text        TEXT NOT NULL,
        created_at  INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
    );
    CREATE INDEX messages_by_session ON messages(session_id, id);",
    // 2: tokens and cost of each turn.
    "CREATE TABLE usage (
        id                  INTEGER PRIMARY KEY AUTOINCREMENT,
        session_id          TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
        model               TEXT NOT NULL,
        input_tokens        INTEGER NOT NULL,
        output_tokens       INTEGER NOT NULL,
        cached_input_tokens INTEGER NOT NULL,
        cost_usd            REAL,
        created_at          INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
    );
    CREATE INDEX usage_by_session ON usage(session_id);",
    // 3: preferences, a single row.
    "CREATE TABLE settings (
        id              INTEGER PRIMARY KEY CHECK (id = 1),
        notifications   INTEGER NOT NULL,
        github_check    INTEGER NOT NULL,
        editor          TEXT
    );",
    // 4: appearance and language. No locale means the system's.
    "ALTER TABLE settings ADD COLUMN theme TEXT NOT NULL DEFAULT 'dark';
    ALTER TABLE settings ADD COLUMN locale TEXT;",
    // 5: snapshots of a session's files. No message means it was taken before
    // restoring another one.
    "CREATE TABLE restore_points (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        session_id  TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
        message_id  INTEGER REFERENCES messages(id) ON DELETE CASCADE,
        commit_id   TEXT NOT NULL,
        created_at  INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
    );
    CREATE INDEX restore_points_by_session ON restore_points(session_id, id);",
    // 6: skills and MCP tools each turn used, under the message that started
    // it. `server` is set only for MCP tools.
    "CREATE TABLE extension_uses (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        session_id  TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
        message_id  INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
        kind        TEXT NOT NULL,
        name        TEXT NOT NULL,
        server      TEXT,
        plugin      TEXT,
        count       INTEGER NOT NULL
    );
    CREATE INDEX extension_uses_by_message ON extension_uses(session_id, message_id);",
    // 7: what new sessions start with, and whether onboarding was completed.
    // Existing users see onboarding once too.
    "ALTER TABLE settings ADD COLUMN session_provider TEXT;
    ALTER TABLE settings ADD COLUMN session_model TEXT;
    ALTER TABLE settings ADD COLUMN session_permission_mode TEXT NOT NULL DEFAULT 'ask';
    ALTER TABLE settings ADD COLUMN onboarded INTEGER NOT NULL DEFAULT 0;",
    // 8: the branch a session started on. Older sessions have none.
    "ALTER TABLE sessions ADD COLUMN branch TEXT;",
    // 9: how much a session's agent thinks. Older sessions use the provider's default.
    "ALTER TABLE sessions ADD COLUMN effort TEXT;",
    // 10: the effort new sessions start with, and the language dictation
    // listens for.
    "ALTER TABLE settings ADD COLUMN session_effort TEXT;
    ALTER TABLE settings ADD COLUMN dictation_language TEXT NOT NULL DEFAULT 'english';",
    // 11: the fonts, the size of the interface text and the heatmap colors.
    "ALTER TABLE settings ADD COLUMN interface_font TEXT NOT NULL DEFAULT 'manrope';
    ALTER TABLE settings ADD COLUMN code_font TEXT NOT NULL DEFAULT 'cascadia-code';
    ALTER TABLE settings ADD COLUMN font_size TEXT NOT NULL DEFAULT 'medium';
    ALTER TABLE settings ADD COLUMN heatmap_palette TEXT NOT NULL DEFAULT 'green';",
    // 12: the font of headings, apart from the code font.
    "ALTER TABLE settings ADD COLUMN heading_font TEXT NOT NULL DEFAULT 'space-grotesk';",
    // 13: the size of the model's context window a turn ran with, so the context a session
    // holds can be shown when it is opened again. Older turns have none.
    "ALTER TABLE usage ADD COLUMN context_window INTEGER;",
    // 14: the context a turn ended with, which is not its total input: a turn makes many
    // requests. Older turns have none, and fall back to their input.
    "ALTER TABLE usage ADD COLUMN context_tokens INTEGER;",
    // 15: the latest usage limits each provider reported, shown before the next turn reports
    // them again. They belong to the account, so no session owns them.
    "CREATE TABLE usage_limits (
        provider TEXT NOT NULL,
        window_minutes INTEGER NOT NULL,
        used_percent REAL NOT NULL,
        resets_at INTEGER,
        PRIMARY KEY (provider, window_minutes)
    );",
    // 16: the color that tints the interface, and how strong it is.
    "ALTER TABLE settings ADD COLUMN tint TEXT NOT NULL DEFAULT 'neutral';
    ALTER TABLE settings ADD COLUMN tint_strength INTEGER NOT NULL DEFAULT 100;",
    // 17: agents the user turned off, by provider id. Those not listed are on, so one installed
    // later can be used without asking.
    "ALTER TABLE settings ADD COLUMN disabled_agents TEXT NOT NULL DEFAULT '';",
    // 18: the guest agent a message was for or came from. Null for the session's own agent.
    "ALTER TABLE messages ADD COLUMN agent TEXT;",
    // 19: the model each agent uses as a guest, and the ones chosen for a single session. An
    // agent without a row uses the one Kira picks.
    "CREATE TABLE agent_models (
        provider TEXT PRIMARY KEY,
        model    TEXT NOT NULL
    );
    CREATE TABLE session_guest_models (
        session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
        provider   TEXT NOT NULL,
        model      TEXT NOT NULL,
        PRIMARY KEY (session_id, provider)
    );",
    // 20: how much each of those thinks. Null leaves it to the provider.
    "ALTER TABLE agent_models ADD COLUMN effort TEXT;
    ALTER TABLE session_guest_models ADD COLUMN effort TEXT;",
    // 21: the speech model dictation uses.
    "ALTER TABLE settings ADD COLUMN dictation_model TEXT NOT NULL DEFAULT 'parakeet';",
];

/// Applies the migrations the database does not have yet, each atomically.
pub(crate) fn run(connection: &mut Connection) -> Result<()> {
    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let applied = usize::try_from(version).map_err(|_| Error::NewerDatabase)?;
    if applied > MIGRATIONS.len() {
        return Err(Error::NewerDatabase);
    }
    for (number, sql) in (version + 1..).zip(&MIGRATIONS[applied..]) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(sql)?;
        transaction.pragma_update(None, "user_version", number)?;
        transaction.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_twice_changes_nothing() {
        let mut connection = Connection::open_in_memory().expect("opens");
        run(&mut connection).expect("migrates");
        run(&mut connection).expect("is already up to date");
    }

    #[test]
    fn saved_settings_get_the_new_defaults() {
        let mut connection = Connection::open_in_memory().expect("opens");
        for (number, sql) in (1..).zip(&MIGRATIONS[..9]) {
            connection.execute_batch(sql).expect("migrates");
            connection
                .pragma_update(None, "user_version", number)
                .expect("sets version");
        }
        connection
            .execute(
                "INSERT INTO settings (id, notifications, github_check, onboarded)
                 VALUES (1, 1, 1, 1)",
                [],
            )
            .expect("saves settings");

        run(&mut connection).expect("migrates");

        let (effort, language): (Option<String>, String) = connection
            .query_row(
                "SELECT session_effort, dictation_language FROM settings",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("reads");
        assert_eq!(effort, None);
        assert_eq!(language, "english");

        let look: (String, String, String, String, String) = connection
            .query_row(
                "SELECT interface_font, code_font, font_size, heatmap_palette, heading_font
                 FROM settings",
                [],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .expect("reads");
        assert_eq!(
            look,
            (
                "manrope".into(),
                "cascadia-code".into(),
                "medium".into(),
                "green".into(),
                "space-grotesk".into()
            )
        );

        let tint: (String, u8) = connection
            .query_row("SELECT tint, tint_strength FROM settings", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .expect("reads");
        assert_eq!(tint, ("neutral".into(), 100));

        let disabled: String = connection
            .query_row("SELECT disabled_agents FROM settings", [], |row| row.get(0))
            .expect("reads");
        assert_eq!(disabled, "");

        let model: String = connection
            .query_row("SELECT dictation_model FROM settings", [], |row| row.get(0))
            .expect("reads");
        assert_eq!(model, "parakeet");
    }

    #[test]
    fn refuses_a_database_from_the_future() {
        let mut connection = Connection::open_in_memory().expect("opens");
        connection
            .pragma_update(None, "user_version", 999)
            .expect("sets version");

        assert!(matches!(run(&mut connection), Err(Error::NewerDatabase)));
    }
}
