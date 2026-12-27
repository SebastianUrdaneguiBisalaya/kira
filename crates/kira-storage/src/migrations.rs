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
    // 22: what the agents did, for the statistics. It has no references, so it stays when its
    // session or project is deleted. How long the turns already recorded took, and how they
    // ended, is not known.
    "CREATE TABLE turn_history (
        id                  INTEGER PRIMARY KEY AUTOINCREMENT,
        project_name        TEXT NOT NULL,
        project_path        TEXT NOT NULL,
        provider            TEXT NOT NULL,
        model               TEXT NOT NULL,
        input_tokens        INTEGER NOT NULL,
        output_tokens       INTEGER NOT NULL,
        cached_input_tokens INTEGER NOT NULL,
        cost_usd            REAL,
        duration_ms         INTEGER,
        result              TEXT,
        ended_at            INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
    );
    CREATE INDEX turn_history_by_time ON turn_history(ended_at);
    CREATE TABLE extension_history (
        id           INTEGER PRIMARY KEY AUTOINCREMENT,
        project_name TEXT NOT NULL,
        project_path TEXT NOT NULL,
        provider     TEXT NOT NULL,
        kind         TEXT NOT NULL,
        name         TEXT NOT NULL,
        server       TEXT,
        plugin       TEXT,
        count        INTEGER NOT NULL,
        used_at      INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
    );
    CREATE INDEX extension_history_by_time ON extension_history(used_at);
    INSERT INTO turn_history
        (project_name, project_path, provider, model, input_tokens, output_tokens,
         cached_input_tokens, cost_usd, ended_at)
    SELECT projects.name, projects.path, sessions.provider, usage.model, usage.input_tokens,
           usage.output_tokens, usage.cached_input_tokens, usage.cost_usd, usage.created_at
    FROM usage
    JOIN sessions ON sessions.id = usage.session_id
    JOIN projects ON projects.id = sessions.project_id
    ORDER BY usage.id;
    INSERT INTO extension_history
        (project_name, project_path, provider, kind, name, server, plugin, count, used_at)
    SELECT projects.name, projects.path, sessions.provider, used.kind, used.name, used.server,
           used.plugin, used.count, messages.created_at
    FROM extension_uses AS used
    JOIN messages ON messages.id = used.message_id
    JOIN sessions ON sessions.id = used.session_id
    JOIN projects ON projects.id = sessions.project_id
    ORDER BY used.id;",
    // Ids are never used again: they also name branches and folders.
    "CREATE TABLE tasks (
        id            INTEGER PRIMARY KEY AUTOINCREMENT,
        session_id    TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
        title         TEXT NOT NULL,
        prompt        TEXT NOT NULL,
        provider      TEXT NOT NULL,
        model         TEXT NOT NULL,
        effort        TEXT,
        changes_files INTEGER NOT NULL,
        state         TEXT NOT NULL,
        result        TEXT,
        error         TEXT,
        worktree      TEXT,
        branch        TEXT,
        created_at    INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
        ended_at      INTEGER
    );
    CREATE INDEX tasks_by_session ON tasks(session_id, id);",
    // The message a task comes after in the chat, and the agents a message mentions that were
    // given no task.
    "ALTER TABLE tasks ADD COLUMN message_id INTEGER NOT NULL DEFAULT 0;
    UPDATE tasks SET message_id = ifnull((
        SELECT MAX(id) FROM messages
        WHERE messages.session_id = tasks.session_id AND messages.created_at <= tasks.created_at
    ), 0);
    CREATE INDEX tasks_by_message ON tasks(session_id, message_id);
    ALTER TABLE messages ADD COLUMN not_started TEXT NOT NULL DEFAULT '';",
    // Which color each project has, counted in the order they were added.
    "ALTER TABLE projects ADD COLUMN color INTEGER NOT NULL DEFAULT 0;
    UPDATE projects SET color = (
        SELECT COUNT(*) FROM projects AS older
        WHERE (older.created_at, older.id) < (projects.created_at, projects.id)
    );",
    // Whether the agent of a new session writes its title.
    "ALTER TABLE settings ADD COLUMN generate_titles INTEGER NOT NULL DEFAULT 1;",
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

        let titles: bool = connection
            .query_row("SELECT generate_titles FROM settings", [], |row| row.get(0))
            .expect("reads");
        assert!(titles);
    }

    #[test]
    fn the_usage_already_recorded_starts_the_history() {
        let mut connection = Connection::open_in_memory().expect("opens");
        for (number, sql) in (1..).zip(&MIGRATIONS[..21]) {
            connection.execute_batch(sql).expect("migrates");
            connection
                .pragma_update(None, "user_version", number)
                .expect("sets version");
        }
        connection
            .execute_batch(
                "INSERT INTO projects (id, name, path) VALUES ('p', 'code', '/code');
                 INSERT INTO sessions
                    (id, project_id, title, provider, model, permission_mode, state, working_dir)
                 VALUES ('s', 'p', 't', 'fake', 'new', 'ask', 'done', '/code');
                 INSERT INTO messages (id, session_id, role, text, created_at)
                 VALUES (1, 's', 'user', 'hi', 5);
                 INSERT INTO usage
                    (session_id, model, input_tokens, output_tokens, cached_input_tokens,
                     cost_usd, created_at)
                 VALUES ('s', 'old', 10, 5, 2, NULL, 7), ('s', 'new', 20, 5, 2, 0.5, 8);
                 INSERT INTO extension_uses (session_id, message_id, kind, name, count)
                 VALUES ('s', 1, 'skill', 'github', 3);",
            )
            .expect("fills");

        run(&mut connection).expect("migrates");

        let read = |sql: &str| -> Vec<String> {
            let mut statement = connection.prepare(sql).expect("prepares");
            let rows = statement.query_map([], |row| row.get(0)).expect("reads");
            rows.collect::<rusqlite::Result<_>>().expect("reads")
        };
        let turns = read(
            "SELECT concat_ws(' ', project_name, project_path, provider, model, input_tokens,
                              ifnull(cost_usd, '?'), ifnull(duration_ms, '?'),
                              ifnull(result, '?'), ended_at)
             FROM turn_history ORDER BY id",
        );
        assert_eq!(
            turns,
            [
                "code /code fake old 10 ? ? ? 7",
                "code /code fake new 20 0.5 ? ? 8"
            ]
        );
        let uses = read(
            "SELECT concat_ws(' ', project_name, provider, kind, name, count, used_at)
             FROM extension_history",
        );
        assert_eq!(uses, ["code fake skill github 3 5"]);
        let kept = read("SELECT CAST(count(*) AS TEXT) FROM usage");
        assert_eq!(kept, ["2"]);
    }

    #[test]
    fn places_the_tasks_of_older_versions_after_the_message_before_them() {
        let mut connection = Connection::open_in_memory().expect("opens");
        let before = MIGRATIONS
            .iter()
            .position(|sql| sql.contains("not_started"))
            .expect("exists");
        for sql in &MIGRATIONS[..before] {
            connection.execute_batch(sql).expect("applies");
        }
        connection
            .pragma_update(None, "user_version", i64::try_from(before).expect("fits"))
            .expect("sets version");
        connection
            .execute_batch(
                "INSERT INTO projects (id, name, path) VALUES ('p', 'code', '/code');
                 INSERT INTO sessions
                    (id, project_id, title, provider, model, permission_mode, state, working_dir)
                 VALUES ('s', 'p', 't', 'fake', 'm', 'ask', 'done', '/code');
                 INSERT INTO messages (id, session_id, role, text, created_at)
                 VALUES (1, 's', 'user', 'one', 10), (2, 's', 'user', 'two', 20);
                 INSERT INTO tasks
                    (session_id, title, prompt, provider, model, changes_files, state, created_at)
                 VALUES ('s', 't', 'p', 'a', 'm', 0, 'done', 5),
                        ('s', 't', 'p', 'a', 'm', 0, 'done', 15),
                        ('s', 't', 'p', 'a', 'm', 0, 'done', 25);",
            )
            .expect("fills");

        run(&mut connection).expect("migrates");

        let mut statement = connection
            .prepare("SELECT message_id FROM tasks ORDER BY id")
            .expect("prepares");
        let places = statement.query_map([], |row| row.get(0)).expect("reads");
        let places: Vec<i64> = places.collect::<rusqlite::Result<_>>().expect("reads");
        assert_eq!(places, [0, 1, 2]);
    }

    #[test]
    fn gives_each_older_project_its_own_color() {
        let mut connection = Connection::open_in_memory().expect("opens");
        let before = 24;
        for (number, sql) in (1..).zip(&MIGRATIONS[..before]) {
            connection.execute_batch(sql).expect("migrates");
            connection
                .pragma_update(None, "user_version", number)
                .expect("sets version");
        }
        connection
            .execute_batch(
                "INSERT INTO projects (name, path, created_at)
                 VALUES ('third', '/c', 20), ('first', '/a', 10), ('second', '/b', 15);",
            )
            .expect("adds");

        run(&mut connection).expect("migrates");

        let colors: Vec<(String, u32)> = connection
            .prepare("SELECT name, color FROM projects ORDER BY color")
            .expect("prepares")
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .expect("reads")
            .collect::<rusqlite::Result<_>>()
            .expect("reads");
        let expected = [("first", 0), ("second", 1), ("third", 2)];
        assert_eq!(
            colors,
            expected.map(|(name, color)| (name.to_owned(), color))
        );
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
