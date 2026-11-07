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
    // v3 : historique (« commits » quotidiens) et suppression douce des tâches
    r#"
    -- Une tâche supprimée est seulement cachée : son nom reste dans l'historique.
    ALTER TABLE tasks ADD COLUMN deleted_at INTEGER;

    -- Un jour terminé, figé à minuit : total du jour (tâches ou pas).
    CREATE TABLE day_commits (
        day          TEXT    PRIMARY KEY,   -- '2026-11-06', jour local
        total_ms     INTEGER NOT NULL,
        committed_at INTEGER NOT NULL
    );

    -- Temps de chaque tâche ce jour-là, avec son nom au moment du commit.
    CREATE TABLE day_task_totals (
        day     TEXT    NOT NULL REFERENCES day_commits(day) ON DELETE CASCADE,
        task_id INTEGER NOT NULL,
        title   TEXT    NOT NULL,
        ms      INTEGER NOT NULL
    );
    CREATE INDEX day_task_totals_by_day ON day_task_totals (day);
    "#,
    // v4 : projets. Une tâche peut appartenir à un projet.
    r#"
    CREATE TABLE projects (
        id          INTEGER PRIMARY KEY,
        name        TEXT    NOT NULL,
        description TEXT    NOT NULL DEFAULT '',
        created_at  INTEGER NOT NULL,   -- début du projet
        deleted_at  INTEGER
    );

    ALTER TABLE tasks ADD COLUMN project_id INTEGER REFERENCES projects(id);
    CREATE INDEX tasks_by_project ON tasks (project_id);
    "#,
    // v5 : ordre des projets, choisi par glisser-déposer
    r#"
    ALTER TABLE projects ADD COLUMN position INTEGER NOT NULL DEFAULT 0;

    -- Ordre de départ : du plus récent au plus ancien, comme avant.
    UPDATE projects SET position = (
        SELECT COUNT(*) FROM projects AS newer
        WHERE newer.created_at > projects.created_at
           OR (newer.created_at = projects.created_at AND newer.id > projects.id)
    ) + 1;
    "#,
    // v6 : les projets et les tâches sans projet partagent le même ordre (liste principale).
    // Ordre de départ = l'affichage d'avant : les projets, puis les tâches sans projet.
    r#"
    CREATE TEMP TABLE new_positions AS
        SELECT 'project' AS kind, id, ROW_NUMBER() OVER (ORDER BY position, id DESC) AS position
        FROM projects WHERE deleted_at IS NULL;
    INSERT INTO new_positions
        SELECT 'task', id,
               (SELECT COUNT(*) FROM projects WHERE deleted_at IS NULL)
                 + ROW_NUMBER() OVER (ORDER BY done, done_at, position, id)
        FROM tasks WHERE project_id IS NULL AND deleted_at IS NULL;
    UPDATE projects
        SET position = (SELECT n.position FROM new_positions n WHERE n.kind = 'project' AND n.id = projects.id)
        WHERE id IN (SELECT id FROM new_positions WHERE kind = 'project');
    UPDATE tasks
        SET position = (SELECT n.position FROM new_positions n WHERE n.kind = 'task' AND n.id = tasks.id)
        WHERE id IN (SELECT id FROM new_positions WHERE kind = 'task');
    DROP TABLE new_positions;
    "#,
    // v7 : playlist de vidéos YouTube
    r#"
    CREATE TABLE tracks (
        id          INTEGER PRIMARY KEY,
        video_id    TEXT    NOT NULL UNIQUE,   -- identifiant YouTube (11 caractères)
        title       TEXT    NOT NULL,
        author      TEXT    NOT NULL DEFAULT '',
        duration_ms INTEGER,                   -- connue après la première lecture
        position    INTEGER NOT NULL,
        added_at    INTEGER NOT NULL
    );
    "#,
    // v8 : plusieurs playlists, et des sons Spotify en plus de YouTube.
    // Un son est désigné par une URI (« youtube:<id> », « spotify:track:<id> »…).
    // playlist_id NULL : « Mes sons », la liste de départ.
    r#"
    CREATE TABLE playlists (
        id         INTEGER PRIMARY KEY,
        name       TEXT    NOT NULL,
        position   INTEGER NOT NULL,
        created_at INTEGER NOT NULL
    );

    CREATE TABLE tracks_v8 (
        id            INTEGER PRIMARY KEY,
        playlist_id   INTEGER REFERENCES playlists(id) ON DELETE CASCADE,
        uri           TEXT    NOT NULL,
        title         TEXT    NOT NULL,
        author        TEXT    NOT NULL DEFAULT '',
        thumbnail_url TEXT,                -- NULL : déduite de l'URI (YouTube)
        duration_ms   INTEGER,             -- connue après la première lecture
        position      INTEGER NOT NULL,
        added_at      INTEGER NOT NULL
    );
    INSERT INTO tracks_v8 (id, uri, title, author, duration_ms, position, added_at)
        SELECT id, 'youtube:' || video_id, title, author, duration_ms, position, added_at
        FROM tracks;
    DROP TABLE tracks;
    ALTER TABLE tracks_v8 RENAME TO tracks;
    CREATE INDEX tracks_by_playlist ON tracks (playlist_id, position);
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
