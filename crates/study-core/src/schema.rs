use rusqlite::Connection;

use crate::error::Result;

/// Migrations, dans l'ordre. Ne jamais modifier une migration déjà publiée :
/// en ajouter une nouvelle à la fin.
const MIGRATIONS: &[&str] = &[
    // v1 : tâches, segments de temps, petites valeurs d'état
    r#"
    CREATE TABLE tasks (
        id         INTEGER PRIMARY KEY,
        title      TEXT    NOT NULL,
        position   INTEGER NOT NULL,
        done       INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL,
        done_at    INTEGER
    );

    -- Un segment = une période où le chrono principal tournait.
    -- task_id NULL : le chrono tournait sans tâche lancée.
    CREATE TABLE segments (
        id         INTEGER PRIMARY KEY,
        task_id    INTEGER REFERENCES tasks(id) ON DELETE SET NULL,
        started_at INTEGER NOT NULL,
        ended_at   INTEGER,
        CHECK (ended_at IS NULL OR ended_at >= started_at)
    );

    -- Au plus un segment ouvert à la fois.
    CREATE UNIQUE INDEX segments_one_open ON segments ((ended_at IS NULL)) WHERE ended_at IS NULL;
    CREATE INDEX segments_by_task  ON segments (task_id);
    CREATE INDEX segments_by_start ON segments (started_at);

    CREATE TABLE meta (
        key   TEXT PRIMARY KEY,
        value INTEGER
    );
    "#,
    // v2 : réglages de l'utilisateur (thème…)
    r#"
    CREATE TABLE settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    "#,
];

pub fn migrate(conn: &mut Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (index + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}
