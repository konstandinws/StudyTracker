use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::{Error, Result};
use crate::model::{Item, ProjectView, Settings, Snapshot, TaskView, ThemeMode};
use crate::schema;
use crate::time::{Millis, local_day_bounds};

/// Tâche à reprendre quand on relance le chrono après une pause.
const META_PAUSED_TASK: &str = "paused_task";
/// Dernier signe de vie de l'app (pour réparer après un crash ou une mise en veille).
const META_HEARTBEAT: &str = "heartbeat";
/// Silence au-delà duquel l'app n'a pas tourné (PC en veille, app gelée) : le chrono
/// est mis en pause au dernier signe de vie. L'app en donne un toutes les 30 s ;
/// la marge couvre un retard.
const MAX_SILENCE: Millis = 2 * 60_000;

const SETTING_THEME: &str = "theme";
/// Dernière place de la fenêtre en mode mini : « x,y » (pixels de l'écran).
const SETTING_MINI_POSITION: &str = "mini_position";

const MAX_TITLE_CHARS: usize = 200;
const MAX_DESCRIPTION_CHARS: usize = 1000;

/// Segment encore ouvert : le chrono principal tourne.
#[derive(Debug, Clone, Copy)]
struct OpenSegment {
    id: i64,
    task_id: Option<i64>,
    started_at: Millis,
}

/// Accès aux données. Toutes les opérations prennent l'heure `now`
/// en paramètre, ce qui rend la logique testable sans attendre.
pub struct Store {
    pub(crate) conn: Connection,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        schema::migrate(&mut conn)?;
        Ok(Self { conn })
    }

    // ------------------------------------------------------------------
    // Chrono principal
    // ------------------------------------------------------------------

    /// Lance le chrono principal. Reprend la tâche mise en pause, s'il y en a une.
    pub fn start_main(&mut self, now: Millis) -> Result<()> {
        let tx = self.conn.transaction()?;
        if open_segment(&tx)?.is_none() {
            let task = resumable_task(&tx)?;
            set_meta(&tx, META_PAUSED_TASK, None)?;
            insert_segment(&tx, task, now)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Met le chrono principal en pause et retient la tâche en cours.
    pub fn pause_main(&mut self, now: Millis) -> Result<()> {
        let tx = self.conn.transaction()?;
        if let Some(segment) = open_segment(&tx)? {
            pause_segment(&tx, segment, now)?;
        }
        tx.commit()?;
        Ok(())
    }

    // ------------------------------------------------------------------
    // Tâches
    // ------------------------------------------------------------------

    /// Lance une tâche. Lance aussi le chrono principal s'il était en pause.
    pub fn start_task(&mut self, id: i64, now: Millis) -> Result<()> {
        let tx = self.conn.transaction()?;
        if task_is_done(&tx, id)? {
            return Err(Error::TaskDone(id));
        }
        let open = open_segment(&tx)?;
        let already_running = open.is_some_and(|s| s.task_id == Some(id));
        if !already_running {
            if let Some(segment) = open {
                close_segment(&tx, segment, now)?;
            }
            insert_segment(&tx, Some(id), now)?;
        }
        set_meta(&tx, META_PAUSED_TASK, None)?;
        tx.commit()?;
        Ok(())
    }

    /// Arrête la tâche en cours. Le chrono principal continue, sans tâche.
    pub fn stop_task(&mut self, now: Millis) -> Result<()> {
        let tx = self.conn.transaction()?;
        detach_task(&tx, None, now)?;
        tx.commit()?;
        Ok(())
    }

    pub fn add_task(&mut self, title: &str, now: Millis) -> Result<i64> {
        let title = clean_title(title)?;
        insert_task(&self.conn, &title, None, now)
    }

    /// Ajoute une tâche à un projet. Elle apparaît aussi dans la liste principale.
    pub fn add_project_task(&mut self, project_id: i64, title: &str, now: Millis) -> Result<i64> {
        let title = clean_title(title)?;
        ensure_project(&self.conn, project_id)?;
        insert_task(&self.conn, &title, Some(project_id), now)
    }

    pub fn rename_task(&mut self, id: i64, title: &str) -> Result<()> {
        let title = clean_title(title)?;
        let changed = self.conn.execute(
            "UPDATE tasks SET title = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![title, id],
        )?;
        if changed == 0 {
            return Err(Error::TaskNotFound(id));
        }
        Ok(())
    }

    /// Range les tâches dans l'ordre donné (les tâches absentes de la liste
    /// gardent leur place relative, après celles-ci).
    pub fn reorder_tasks(&mut self, ids: &[i64]) -> Result<()> {
        let items: Vec<Item> = ids.iter().map(|&id| Item::Task(id)).collect();
        self.reorder(&items)
    }

    /// Range les éléments d'un groupe dans l'ordre donné : les tâches d'un projet,
    /// ou la liste principale (projets et tâches sans projet mêlés).
    pub fn reorder(&mut self, items: &[Item]) -> Result<()> {
        let tx = self.conn.transaction()?;
        set_positions(&tx, items)?;
        tx.commit()?;
        Ok(())
    }

    /// Range une tâche dans un projet (ou dans la liste principale avec `None`),
    /// puis range ce groupe dans l'ordre `order` (la tâche comprise).
    pub fn move_task(&mut self, id: i64, project_id: Option<i64>, order: &[Item]) -> Result<()> {
        let tx = self.conn.transaction()?;
        task_is_done(&tx, id)?; // vérifie que la tâche existe
        if let Some(project) = project_id {
            ensure_project(&tx, project)?;
        }
        tx.execute(
            "UPDATE tasks SET project_id = ?1 WHERE id = ?2",
            params![project_id, id],
        )?;
        set_positions(&tx, order)?;
        tx.commit()?;
        Ok(())
    }

    /// Coche ou décoche une tâche. Terminer la tâche en cours l'arrête,
    /// sans passer à la suivante : le chrono principal continue.
    pub fn set_task_done(&mut self, id: i64, done: bool, now: Millis) -> Result<()> {
        let tx = self.conn.transaction()?;
        task_is_done(&tx, id)?; // vérifie que la tâche existe
        if done {
            detach_task(&tx, Some(id), now)?;
        }
        tx.execute(
            "UPDATE tasks SET done = ?1, done_at = ?2 WHERE id = ?3",
            params![done, done.then_some(now), id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Supprime une tâche de la liste. Son temps reste compté, et son nom
    /// reste visible dans l'historique (elle est seulement cachée).
    pub fn delete_task(&mut self, id: i64, now: Millis) -> Result<()> {
        let tx = self.conn.transaction()?;
        task_is_done(&tx, id)?; // vérifie que la tâche existe
        detach_task(&tx, Some(id), now)?;
        tx.execute(
            "UPDATE tasks SET deleted_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        tx.commit()?;
        Ok(())
    }

    // ------------------------------------------------------------------
    // Projets
    // ------------------------------------------------------------------

    /// Crée un projet avec ses premières tâches, en tête de liste.
    /// Le projet commence à `now`. Les tâches au titre vide sont ignorées.
    pub fn create_project(
        &mut self,
        name: &str,
        description: &str,
        tasks: &[String],
        now: Millis,
    ) -> Result<i64> {
        let name = clean_name(name)?;
        let description = clean_description(description);
        let tx = self.conn.transaction()?;
        let position: i64 = tx.query_row(
            &format!("SELECT COALESCE(MIN(position), 1) - 1 FROM ({ROOT_POSITIONS})"),
            [],
            |row| row.get(0),
        )?;
        tx.execute(
            "INSERT INTO projects (name, description, created_at, position) VALUES (?1, ?2, ?3, ?4)",
            params![name, description, now, position],
        )?;
        let id = tx.last_insert_rowid();
        for title in tasks {
            if let Ok(title) = clean_title(title) {
                insert_task(&tx, &title, Some(id), now)?;
            }
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn update_project(&mut self, id: i64, name: &str, description: &str) -> Result<()> {
        let name = clean_name(name)?;
        let description = clean_description(description);
        let changed = self.conn.execute(
            "UPDATE projects SET name = ?1, description = ?2 WHERE id = ?3 AND deleted_at IS NULL",
            params![name, description, id],
        )?;
        if changed == 0 {
            return Err(Error::ProjectNotFound(id));
        }
        Ok(())
    }

    /// Supprime un projet et ses tâches. Comme pour une tâche seule, le temps
    /// reste compté et les noms restent visibles dans l'historique.
    pub fn delete_project(&mut self, id: i64, now: Millis) -> Result<()> {
        let tx = self.conn.transaction()?;
        ensure_project(&tx, id)?;
        let task_ids: Vec<i64> = {
            let mut stmt =
                tx.prepare("SELECT id FROM tasks WHERE project_id = ?1 AND deleted_at IS NULL")?;
            let ids = stmt
                .query_map([id], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<i64>>>()?;
            ids
        };
        for task in task_ids {
            detach_task(&tx, Some(task), now)?;
        }
        tx.execute(
            "UPDATE tasks SET deleted_at = ?1 WHERE project_id = ?2 AND deleted_at IS NULL",
            params![now, id],
        )?;
        tx.execute(
            "UPDATE projects SET deleted_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        tx.commit()?;
        Ok(())
    }

    // ------------------------------------------------------------------
    // Réglages
    // ------------------------------------------------------------------

    pub fn settings(&self) -> Result<Settings> {
        let theme = get_setting(&self.conn, SETTING_THEME)?
            .and_then(|value| ThemeMode::parse(&value))
            .unwrap_or_default();
        Ok(Settings { theme })
    }

    pub fn set_theme(&mut self, theme: ThemeMode) -> Result<()> {
        set_setting(&self.conn, SETTING_THEME, theme.as_str())
    }

    /// Où était la fenêtre la dernière fois en mode mini (coin haut-gauche, en pixels).
    pub fn mini_position(&self) -> Result<Option<(i32, i32)>> {
        Ok(get_setting(&self.conn, SETTING_MINI_POSITION)?.and_then(|value| {
            let (x, y) = value.split_once(',')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        }))
    }

    pub fn set_mini_position(&mut self, x: i32, y: i32) -> Result<()> {
        set_setting(&self.conn, SETTING_MINI_POSITION, &format!("{x},{y}"))
    }

    // ------------------------------------------------------------------
    // Robustesse
    // ------------------------------------------------------------------

    /// Note un signe de vie. À appeler régulièrement pendant que l'app tourne,
    /// et avant toute action ou lecture du temps.
    ///
    /// Si le chrono tourne et que le dernier signe de vie est trop ancien, le PC
    /// sort de veille : ce temps ne compte pas. Le chrono est mis en pause au
    /// dernier signe de vie, sur la même tâche. Renvoie vrai dans ce cas.
    pub fn heartbeat(&mut self, now: Millis) -> Result<bool> {
        let tx = self.conn.transaction()?;
        let mut paused = false;
        if let Some(segment) = open_segment(&tx)? {
            // Un segment lancé après le dernier signe de vie compte à partir de son début.
            let last_seen = get_meta(&tx, META_HEARTBEAT)?
                .map_or(segment.started_at, |seen| seen.max(segment.started_at));
            if now - last_seen > MAX_SILENCE {
                pause_segment(&tx, segment, last_seen)?;
                paused = true;
            }
        }
        set_meta(&tx, META_HEARTBEAT, Some(now))?;
        tx.commit()?;
        Ok(paused)
    }

    /// Au lancement : un segment encore ouvert veut dire que l'app s'est
    /// arrêtée sans pause (crash, coupure). On le ferme au dernier signe
    /// de vie et on passe en pause, sur la même tâche.
    pub fn recover(&mut self, now: Millis) -> Result<()> {
        let tx = self.conn.transaction()?;
        if let Some(segment) = open_segment(&tx)? {
            let last_seen = get_meta(&tx, META_HEARTBEAT)?.unwrap_or(segment.started_at);
            pause_segment(&tx, segment, last_seen.min(now))?;
        }
        tx.commit()?;
        Ok(())
    }

    // ------------------------------------------------------------------
    // Lecture
    // ------------------------------------------------------------------

    /// État complet pour le jour local en cours.
    pub fn snapshot(&self, now: Millis) -> Result<Snapshot> {
        self.snapshot_for_day(now, local_day_bounds(now))
    }

    /// État complet pour un jour donné par ses bornes `[début, fin)`.
    pub fn snapshot_for_day(&self, now: Millis, day: (Millis, Millis)) -> Result<Snapshot> {
        let (day_start, day_end) = day;
        let open = open_segment(&self.conn)?;
        let current_task_id = match open {
            Some(segment) => segment.task_id,
            None => resumable_task(&self.conn)?,
        };

        // Segments fermés qui touchent le jour, coupés aux bornes du jour.
        let today_closed_ms: Millis = self.conn.query_row(
            "SELECT COALESCE(SUM(MIN(ended_at, ?2) - MAX(started_at, ?1)), 0)
             FROM segments
             WHERE ended_at IS NOT NULL AND ended_at > ?1 AND started_at < ?2",
            params![day_start, day_end],
            |row| row.get(0),
        )?;

        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.title, t.done, COALESCE(SUM(s.ended_at - s.started_at), 0), t.project_id
             FROM tasks t
             LEFT JOIN segments s ON s.task_id = t.id AND s.ended_at IS NOT NULL
             WHERE t.deleted_at IS NULL
             GROUP BY t.id
             ORDER BY t.done, t.done_at, t.position, t.id",
        )?;
        let tasks = stmt
            .query_map([], |row| {
                Ok(TaskView {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    done: row.get(2)?,
                    closed_ms: row.get(3)?,
                    project_id: row.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let mut stmt = self.conn.prepare(
            "SELECT p.id, p.name, p.description, p.created_at,
                    COALESCE((SELECT SUM(s.ended_at - s.started_at)
                              FROM segments s JOIN tasks t ON t.id = s.task_id
                              WHERE t.project_id = p.id AND s.ended_at IS NOT NULL), 0)
             FROM projects p
             WHERE p.deleted_at IS NULL
             ORDER BY p.position, p.id DESC",
        )?;
        let projects = stmt
            .query_map([], |row| {
                Ok(ProjectView {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    created_at: row.get(3)?,
                    closed_ms: row.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        // Liste principale : projets et tâches sans projet dans l'ordre choisi,
        // puis les tâches sans projet terminées.
        let mut stmt = self.conn.prepare(
            "SELECT is_project, id FROM (
                 SELECT 1 AS is_project, id, position, 0 AS done, NULL AS done_at
                 FROM projects WHERE deleted_at IS NULL
                 UNION ALL
                 SELECT 0, id, position, done, done_at
                 FROM tasks WHERE project_id IS NULL AND deleted_at IS NULL
             )
             ORDER BY done, done_at, position, is_project DESC, id",
        )?;
        let root = stmt
            .query_map([], |row| {
                let id = row.get(1)?;
                Ok(if row.get(0)? { Item::Project(id) } else { Item::Task(id) })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        Ok(Snapshot {
            now,
            day_start,
            day_end,
            running: open.is_some(),
            running_since: open.map(|s| s.started_at),
            current_task_id,
            today_closed_ms,
            tasks,
            projects,
            root,
        })
    }
}

// ----------------------------------------------------------------------
// Petites fonctions SQL partagées
// ----------------------------------------------------------------------

fn open_segment(conn: &Connection) -> Result<Option<OpenSegment>> {
    Ok(conn
        .query_row(
            "SELECT id, task_id, started_at FROM segments WHERE ended_at IS NULL",
            [],
            |row| {
                Ok(OpenSegment {
                    id: row.get(0)?,
                    task_id: row.get(1)?,
                    started_at: row.get(2)?,
                })
            },
        )
        .optional()?)
}

/// Positions de la liste principale : projets et tâches sans projet partagent le même ordre.
/// (Les tâches d'un projet ont leur propre ordre, à l'intérieur du projet.)
const ROOT_POSITIONS: &str = "SELECT position FROM projects WHERE deleted_at IS NULL
     UNION ALL
     SELECT position FROM tasks WHERE project_id IS NULL AND deleted_at IS NULL";

/// Ajoute une tâche à la fin de son groupe (son projet, ou la liste principale).
fn insert_task(conn: &Connection, title: &str, project_id: Option<i64>, now: Millis) -> Result<i64> {
    let position: i64 = match project_id {
        Some(project) => conn.query_row(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM tasks
             WHERE project_id = ?1 AND deleted_at IS NULL",
            [project],
            |row| row.get(0),
        )?,
        None => conn.query_row(
            &format!("SELECT COALESCE(MAX(position), 0) + 1 FROM ({ROOT_POSITIONS})"),
            [],
            |row| row.get(0),
        )?,
    };
    conn.execute(
        "INSERT INTO tasks (title, position, created_at, project_id) VALUES (?1, ?2, ?3, ?4)",
        params![title, position, now, project_id],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Range ces éléments dans l'ordre donné (positions 1, 2, 3…).
fn set_positions(conn: &Connection, items: &[Item]) -> Result<()> {
    for (index, item) in items.iter().enumerate() {
        let position = index as i64 + 1;
        match *item {
            Item::Task(id) => conn.execute(
                "UPDATE tasks SET position = ?1 WHERE id = ?2 AND deleted_at IS NULL",
                params![position, id],
            )?,
            Item::Project(id) => conn.execute(
                "UPDATE projects SET position = ?1 WHERE id = ?2 AND deleted_at IS NULL",
                params![position, id],
            )?,
        };
    }
    Ok(())
}

/// Erreur si le projet n'existe pas (ou a été supprimé).
fn ensure_project(conn: &Connection, id: i64) -> Result<()> {
    conn.query_row(
        "SELECT 1 FROM projects WHERE id = ?1 AND deleted_at IS NULL",
        [id],
        |_| Ok(()),
    )
    .optional()?
    .ok_or(Error::ProjectNotFound(id))
}

fn insert_segment(conn: &Connection, task_id: Option<i64>, at: Millis) -> Result<()> {
    conn.execute(
        "INSERT INTO segments (task_id, started_at) VALUES (?1, ?2)",
        params![task_id, at],
    )?;
    Ok(())
}

fn close_segment(conn: &Connection, segment: OpenSegment, at: Millis) -> Result<()> {
    conn.execute(
        "UPDATE segments SET ended_at = ?1 WHERE id = ?2",
        params![at.max(segment.started_at), segment.id],
    )?;
    Ok(())
}

/// Arrête le chrono à `at` et retient la tâche, pour la reprendre au prochain départ.
fn pause_segment(conn: &Connection, segment: OpenSegment, at: Millis) -> Result<()> {
    close_segment(conn, segment, at)?;
    set_meta(conn, META_PAUSED_TASK, segment.task_id)
}

/// Retire la tâche en cours (ou seulement `only`, si précisée) sans arrêter
/// le chrono principal : le segment est coupé et un segment sans tâche prend
/// le relais. Oublie aussi la tâche mise en pause si c'est elle.
fn detach_task(conn: &Connection, only: Option<i64>, now: Millis) -> Result<()> {
    let concerned = |task: Option<i64>| task.is_some() && (only.is_none() || task == only);
    if let Some(segment) = open_segment(conn)? {
        if concerned(segment.task_id) {
            close_segment(conn, segment, now)?;
            insert_segment(conn, None, now)?;
        }
    }
    if concerned(get_meta(conn, META_PAUSED_TASK)?) {
        set_meta(conn, META_PAUSED_TASK, None)?;
    }
    Ok(())
}

/// Renvoie si la tâche est terminée, ou une erreur si elle n'existe pas
/// (ou a été supprimée).
fn task_is_done(conn: &Connection, id: i64) -> Result<bool> {
    conn.query_row(
        "SELECT done FROM tasks WHERE id = ?1 AND deleted_at IS NULL",
        [id],
        |row| row.get(0),
    )
    .optional()?
    .ok_or(Error::TaskNotFound(id))
}

/// Tâche mise en pause, si elle existe encore et n'est pas terminée.
fn resumable_task(conn: &Connection) -> Result<Option<i64>> {
    let Some(id) = get_meta(conn, META_PAUSED_TASK)? else {
        return Ok(None);
    };
    let done: Option<bool> = conn
        .query_row(
            "SELECT done FROM tasks WHERE id = ?1 AND deleted_at IS NULL",
            [id],
            |row| row.get(0),
        )
        .optional()?;
    Ok((done == Some(false)).then_some(id))
}

fn get_meta(conn: &Connection, key: &str) -> Result<Option<i64>> {
    Ok(conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
            row.get::<_, Option<i64>>(0)
        })
        .optional()?
        .flatten())
}

fn set_meta(conn: &Connection, key: &str, value: Option<i64>) -> Result<()> {
    conn.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| row.get(0))
        .optional()?)
}

fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

fn clean_title(title: &str) -> Result<String> {
    let title = title.trim();
    if title.is_empty() {
        return Err(Error::EmptyTitle);
    }
    Ok(title.chars().take(MAX_TITLE_CHARS).collect())
}

fn clean_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::EmptyProjectName);
    }
    Ok(name.chars().take(MAX_TITLE_CHARS).collect())
}

fn clean_description(description: &str) -> String {
    description.trim().chars().take(MAX_DESCRIPTION_CHARS).collect()
}

// ----------------------------------------------------------------------
// Tests
// ----------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: Millis = 60_000;
    const DAY_LEN: Millis = 24 * 60 * MIN;
    const DAY: (Millis, Millis) = (0, DAY_LEN);

    fn store() -> Store {
        Store::open_in_memory().unwrap()
    }

    fn snap(s: &Store, now: Millis) -> Snapshot {
        s.snapshot_for_day(now, DAY).unwrap()
    }

    #[test]
    fn main_timer_keeps_running_between_tasks() {
        let mut s = store();
        let a = s.add_task("Séries entières", 0).unwrap();
        let b = s.add_task("Fiche thermo", 0).unwrap();

        s.start_task(a, 0).unwrap();
        s.start_task(b, 10 * MIN).unwrap(); // changement de tâche
        s.stop_task(25 * MIN).unwrap(); // plus de tâche, le chrono continue

        let state = snap(&s, 30 * MIN);
        assert!(state.running);
        assert_eq!(state.current_task_id, None);
        assert_eq!(state.today_ms(), 30 * MIN);
        assert_eq!(state.task_ms(a), Some(10 * MIN));
        assert_eq!(state.task_ms(b), Some(15 * MIN));
    }

    #[test]
    fn finishing_the_active_task_does_not_start_the_next_one() {
        let mut s = store();
        let a = s.add_task("A", 0).unwrap();
        let b = s.add_task("B", 0).unwrap();

        s.start_task(a, 0).unwrap();
        s.set_task_done(a, true, 20 * MIN).unwrap();

        let state = snap(&s, 30 * MIN);
        assert!(state.running, "le chrono principal continue");
        assert_eq!(state.current_task_id, None, "aucune tâche suivante lancée");
        assert_eq!(state.today_ms(), 30 * MIN);
        assert_eq!(state.task_ms(a), Some(20 * MIN));
        assert_eq!(state.task_ms(b), Some(0));
        assert!(state.tasks.iter().find(|t| t.id == a).unwrap().done);
    }

    #[test]
    fn done_tasks_go_to_the_bottom() {
        let mut s = store();
        let a = s.add_task("A", 0).unwrap();
        let b = s.add_task("B", 0).unwrap();
        s.set_task_done(a, true, MIN).unwrap();
        let ids: Vec<i64> = snap(&s, MIN).tasks.iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![b, a]);
    }

    #[test]
    fn tasks_can_be_reordered() {
        let mut s = store();
        let a = s.add_task("A", 0).unwrap();
        let b = s.add_task("B", 0).unwrap();
        let c = s.add_task("C", 0).unwrap();
        let ids = |s: &Store| snap(s, 0).tasks.iter().map(|t| t.id).collect::<Vec<_>>();

        s.reorder_tasks(&[c, a, b]).unwrap();
        assert_eq!(ids(&s), vec![c, a, b]);

        // Une nouvelle tâche arrive à la fin, sans casser l'ordre choisi
        let d = s.add_task("D", 0).unwrap();
        assert_eq!(ids(&s), vec![c, a, b, d]);
    }

    #[test]
    fn pause_then_resume_keeps_the_task() {
        let mut s = store();
        let a = s.add_task("A", 0).unwrap();

        s.start_task(a, 0).unwrap();
        s.pause_main(10 * MIN).unwrap();

        let paused = snap(&s, 50 * MIN);
        assert!(!paused.running);
        assert_eq!(paused.current_task_id, Some(a));
        assert_eq!(paused.today_ms(), 10 * MIN, "la pause n'est pas comptée");

        s.start_main(50 * MIN).unwrap();
        let resumed = snap(&s, 60 * MIN);
        assert!(resumed.running);
        assert_eq!(resumed.current_task_id, Some(a));
        assert_eq!(resumed.today_ms(), 20 * MIN);
        assert_eq!(resumed.task_ms(a), Some(20 * MIN));
    }

    #[test]
    fn starting_a_task_while_paused_starts_the_main_timer() {
        let mut s = store();
        let a = s.add_task("A", 0).unwrap();
        s.start_task(a, 0).unwrap();
        let state = snap(&s, 5 * MIN);
        assert!(state.running);
        assert_eq!(state.today_ms(), 5 * MIN);
    }

    #[test]
    fn time_is_split_at_midnight() {
        let mut s = store();
        let day2 = (DAY_LEN, 2 * DAY_LEN);

        // Révision de 23 h 30 à 0 h 30
        s.start_main(DAY_LEN - 30 * MIN).unwrap();
        s.pause_main(DAY_LEN + 30 * MIN).unwrap();

        let now = DAY_LEN + 60 * MIN;
        assert_eq!(s.snapshot_for_day(now, DAY).unwrap().today_ms(), 30 * MIN);
        assert_eq!(s.snapshot_for_day(now, day2).unwrap().today_ms(), 30 * MIN);
    }

    #[test]
    fn running_segment_started_yesterday_only_counts_today_part() {
        let mut s = store();
        let day2 = (DAY_LEN, 2 * DAY_LEN);
        s.start_main(DAY_LEN - 30 * MIN).unwrap();
        let state = s.snapshot_for_day(DAY_LEN + 10 * MIN, day2).unwrap();
        assert_eq!(state.today_ms(), 10 * MIN);
    }

    /// Signes de vie toutes les 30 s, de `from` (exclu) à `to` (inclus), comme l'app.
    fn beat(s: &mut Store, from: Millis, to: Millis) {
        let mut at = from;
        while at < to {
            at = (at + MIN / 2).min(to);
            assert!(!s.heartbeat(at).unwrap(), "pas de veille à {at} ms");
        }
    }

    #[test]
    fn recover_closes_a_forgotten_segment_at_last_heartbeat() {
        let mut s = store();
        let a = s.add_task("A", 0).unwrap();
        s.start_task(a, 0).unwrap();
        beat(&mut s, 0, 10 * MIN);
        // ... crash, l'app est relancée une heure plus tard
        s.recover(70 * MIN).unwrap();

        let state = snap(&s, 70 * MIN);
        assert!(!state.running);
        assert_eq!(state.current_task_id, Some(a), "reprend la même tâche");
        assert_eq!(state.task_ms(a), Some(10 * MIN));
        assert_eq!(state.today_ms(), 10 * MIN);
    }

    #[test]
    fn time_asleep_is_not_counted() {
        let mut s = store();
        let a = s.add_task("A", 0).unwrap();
        s.start_task(a, 0).unwrap();
        beat(&mut s, 0, 20 * MIN);
        assert!(snap(&s, 20 * MIN).running, "des signes de vie réguliers : le chrono tourne");

        // PC en veille de 20 min à 3 h : au réveil, pause au dernier signe de vie.
        assert!(s.heartbeat(180 * MIN).unwrap());
        let state = snap(&s, 180 * MIN);
        assert!(!state.running);
        assert_eq!(state.today_ms(), 20 * MIN);
        assert_eq!(state.task_ms(a), Some(20 * MIN));
        assert_eq!(state.current_task_id, Some(a), "reprend la même tâche");

        // Plus rien à corriger ensuite, et la reprise compte à nouveau.
        assert!(!s.heartbeat(180 * MIN + MIN / 2).unwrap());
        s.start_main(181 * MIN).unwrap();
        assert_eq!(snap(&s, 191 * MIN).task_ms(a), Some(30 * MIN));
    }

    #[test]
    fn a_night_asleep_does_not_count_for_either_day() {
        let mut s = store();
        let day2 = (DAY_LEN, 2 * DAY_LEN);
        // Lancé à 23 h, PC en veille à 23 h 30, réveillé le lendemain à 8 h.
        s.start_main(DAY_LEN - 60 * MIN).unwrap();
        beat(&mut s, DAY_LEN - 60 * MIN, DAY_LEN - 30 * MIN);
        assert!(s.heartbeat(DAY_LEN + 8 * 60 * MIN).unwrap());

        let now = DAY_LEN + 8 * 60 * MIN;
        assert_eq!(s.snapshot_for_day(now, DAY).unwrap().today_ms(), 30 * MIN);
        assert_eq!(s.snapshot_for_day(now, day2).unwrap().today_ms(), 0);
    }

    #[test]
    fn a_timer_started_after_an_old_heartbeat_keeps_running() {
        let mut s = store();
        s.heartbeat(0).unwrap();
        // Le chrono démarre avant le premier signe de vie de cette session.
        s.start_main(60 * MIN).unwrap();
        assert!(!s.heartbeat(60 * MIN + MIN / 2).unwrap());
        assert!(snap(&s, 61 * MIN).running);
    }

    #[test]
    fn deleting_the_active_task_keeps_the_day_total() {
        let mut s = store();
        let a = s.add_task("A", 0).unwrap();
        s.start_task(a, 0).unwrap();
        s.delete_task(a, 10 * MIN).unwrap();

        let state = snap(&s, 20 * MIN);
        assert!(state.running);
        assert_eq!(state.current_task_id, None);
        assert!(state.tasks.is_empty());
        assert_eq!(state.today_ms(), 20 * MIN);
    }

    #[test]
    fn cannot_start_a_done_task() {
        let mut s = store();
        let a = s.add_task("A", 0).unwrap();
        s.set_task_done(a, true, 0).unwrap();
        assert!(matches!(s.start_task(a, MIN), Err(Error::TaskDone(_))));
    }

    #[test]
    fn titles_are_trimmed_and_must_not_be_empty() {
        let mut s = store();
        assert!(matches!(s.add_task("   ", 0), Err(Error::EmptyTitle)));
        let a = s.add_task("  Anki  ", 0).unwrap();
        s.rename_task(a, " Anki : 120 cartes ").unwrap();
        assert_eq!(snap(&s, 0).tasks[0].title, "Anki : 120 cartes");
        assert!(matches!(s.rename_task(999, "x"), Err(Error::TaskNotFound(999))));
    }

    #[test]
    fn theme_follows_the_system_until_chosen() {
        let mut s = store();
        assert_eq!(s.settings().unwrap().theme, ThemeMode::System);
        s.set_theme(ThemeMode::Light).unwrap();
        assert_eq!(s.settings().unwrap().theme, ThemeMode::Light);
        s.set_theme(ThemeMode::Dark).unwrap();
        assert_eq!(s.settings().unwrap().theme, ThemeMode::Dark);
    }

    #[test]
    fn the_mini_window_position_is_remembered() {
        let mut s = store();
        assert_eq!(s.mini_position().unwrap(), None);
        s.set_mini_position(1650, 40).unwrap();
        assert_eq!(s.mini_position().unwrap(), Some((1650, 40)));
        // Écran à gauche de l'écran principal : coordonnées négatives.
        s.set_mini_position(-1200, -8).unwrap();
        assert_eq!(s.mini_position().unwrap(), Some((-1200, -8)));
    }

    fn project_task(s: &Store, project: i64, title: &str) -> i64 {
        snap(s, 0)
            .tasks
            .iter()
            .find(|t| t.project_id == Some(project) && t.title == title)
            .unwrap()
            .id
    }

    #[test]
    fn a_project_groups_its_tasks_and_their_time() {
        let mut s = store();
        let tasks = ["Analyse".to_string(), "   ".to_string(), "Algèbre".to_string()];
        let p = s.create_project("  Partiels  ", " Janvier ", &tasks, 5 * MIN).unwrap();

        let state = snap(&s, 5 * MIN);
        let project = &state.projects[0];
        assert_eq!(project.name, "Partiels");
        assert_eq!(project.description, "Janvier");
        assert_eq!(project.created_at, 5 * MIN, "le projet commence à sa création");
        let titles: Vec<&str> = state
            .tasks
            .iter()
            .filter(|t| t.project_id == Some(p))
            .map(|t| t.title.as_str())
            .collect();
        assert_eq!(titles, vec!["Analyse", "Algèbre"], "les tâches vides sont ignorées");

        let analyse = project_task(&s, p, "Analyse");
        let free = s.add_task("Hors projet", 5 * MIN).unwrap();
        let probas = s.add_project_task(p, "Probas", 5 * MIN).unwrap();
        s.start_task(analyse, 10 * MIN).unwrap();
        s.start_task(free, 30 * MIN).unwrap();
        s.start_task(probas, 40 * MIN).unwrap();

        let state = snap(&s, 50 * MIN);
        // 20 min d'Analyse + 10 min de Probas (en cours) ; le reste est hors projet
        assert_eq!(state.project_ms(p), Some(30 * MIN));
        assert_eq!(state.today_ms(), 40 * MIN);
    }

    fn project_ids(s: &Store) -> Vec<i64> {
        snap(s, 0).projects.iter().map(|p| p.id).collect()
    }

    /// Tâches d'un groupe (projet, ou `None` = sans projet), dans l'ordre affiché.
    fn group(s: &Store, project: Option<i64>) -> Vec<i64> {
        snap(s, 0)
            .tasks
            .iter()
            .filter(|t| t.project_id == project)
            .map(|t| t.id)
            .collect()
    }

    fn root(s: &Store) -> Vec<Item> {
        snap(s, 0).root
    }

    use Item::{Project as P, Task as T};

    #[test]
    fn new_projects_go_first_and_projects_can_be_reordered() {
        let mut s = store();
        let a = s.create_project("A", "", &[], 0).unwrap();
        let b = s.create_project("B", "", &[], MIN).unwrap();
        assert_eq!(project_ids(&s), vec![b, a], "le plus récent en tête");

        s.reorder(&[P(a), P(b)]).unwrap();
        assert_eq!(project_ids(&s), vec![a, b]);

        let c = s.create_project("C", "", &[], 2 * MIN).unwrap();
        assert_eq!(project_ids(&s), vec![c, a, b], "un nouveau projet arrive en tête");
    }

    #[test]
    fn projects_and_free_tasks_share_the_main_list() {
        let mut s = store();
        let x = s.add_task("X", 0).unwrap();
        let p = s.create_project("P", "", &["dans P".to_string()], 0).unwrap();
        let y = s.add_task("Y", 0).unwrap();
        assert_eq!(
            root(&s),
            vec![P(p), T(x), T(y)],
            "nouveau projet en tête, nouvelle tâche à la fin ; les tâches du projet n'y sont pas"
        );

        // Le dossier se range entre deux tâches
        s.reorder(&[T(x), P(p), T(y)]).unwrap();
        assert_eq!(root(&s), vec![T(x), P(p), T(y)]);
        let z = s.add_task("Z", 0).unwrap();
        assert_eq!(root(&s), vec![T(x), P(p), T(y), T(z)]);

        // Une tâche terminée descend en bas de la liste, sous les dossiers
        s.set_task_done(x, true, MIN).unwrap();
        assert_eq!(root(&s), vec![P(p), T(y), T(z), T(x)]);
    }

    #[test]
    fn a_task_can_move_into_and_out_of_a_project() {
        let mut s = store();
        let p = s.create_project("P", "", &["A".to_string()], 0).unwrap();
        let a = project_task(&s, p, "A");
        let x = s.add_task("X", 0).unwrap();
        let y = s.add_task("Y", 0).unwrap();

        // X entre dans le projet, avant A
        s.move_task(x, Some(p), &[T(x), T(a)]).unwrap();
        assert_eq!(group(&s, Some(p)), vec![x, a]);
        assert_eq!(root(&s), vec![P(p), T(y)]);

        // A sort du projet et se place entre Y et le dossier
        s.move_task(a, None, &[T(y), T(a), P(p)]).unwrap();
        assert_eq!(group(&s, Some(p)), vec![x]);
        assert_eq!(root(&s), vec![T(y), T(a), P(p)]);

        assert!(matches!(s.move_task(a, Some(999), &[T(a)]), Err(Error::ProjectNotFound(999))));
        assert!(matches!(s.move_task(999, None, &[]), Err(Error::TaskNotFound(999))));
    }

    #[test]
    fn a_new_task_in_a_project_goes_to_the_end_of_the_project() {
        let mut s = store();
        let p = s.create_project("P", "", &["A".to_string(), "B".to_string()], 0).unwrap();
        let (a, b) = (project_task(&s, p, "A"), project_task(&s, p, "B"));
        s.reorder_tasks(&[b, a]).unwrap();
        let c = s.add_project_task(p, "C", 0).unwrap();
        assert_eq!(group(&s, Some(p)), vec![b, a, c]);
    }

    #[test]
    fn a_task_moved_into_a_project_brings_its_time() {
        let mut s = store();
        let p = s.create_project("P", "", &[], 0).unwrap();
        let x = s.add_task("X", 0).unwrap();
        s.start_task(x, 0).unwrap();
        s.pause_main(25 * MIN).unwrap();
        s.move_task(x, Some(p), &[T(x)]).unwrap();
        assert_eq!(snap(&s, 30 * MIN).project_ms(p), Some(25 * MIN));
    }

    #[test]
    fn deleting_a_project_hides_its_tasks_but_keeps_the_time() {
        let mut s = store();
        let p = s.create_project("P", "", &["A".to_string()], 0).unwrap();
        let a = project_task(&s, p, "A");
        let b = s.add_task("B", 0).unwrap();
        s.start_task(a, 0).unwrap();
        s.delete_project(p, 10 * MIN).unwrap();

        let state = snap(&s, 20 * MIN);
        assert!(state.projects.is_empty());
        assert_eq!(state.tasks.iter().map(|t| t.id).collect::<Vec<_>>(), vec![b]);
        assert!(state.running, "le chrono principal continue");
        assert_eq!(state.current_task_id, None);
        assert_eq!(state.today_ms(), 20 * MIN);
        assert!(matches!(s.add_project_task(p, "C", 0), Err(Error::ProjectNotFound(_))));
        assert!(matches!(s.delete_project(p, 0), Err(Error::ProjectNotFound(_))));
    }

    #[test]
    fn project_names_are_trimmed_and_must_not_be_empty() {
        let mut s = store();
        assert!(matches!(s.create_project("  ", "", &[], 0), Err(Error::EmptyProjectName)));
        let p = s.create_project("P", "", &[], 0).unwrap();
        s.update_project(p, " Mémoire ", " Chapitre 2 ").unwrap();
        let project = &snap(&s, 0).projects[0];
        assert_eq!(project.name, "Mémoire");
        assert_eq!(project.description, "Chapitre 2");
        assert!(matches!(s.update_project(p, " ", ""), Err(Error::EmptyProjectName)));
        assert!(matches!(s.update_project(999, "x", ""), Err(Error::ProjectNotFound(999))));
    }

    #[test]
    fn data_survives_closing_and_reopening() {
        let path = std::env::temp_dir().join(format!("study-core-test-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let mut s = Store::open(&path).unwrap();
            let a = s.add_task("A", 0).unwrap();
            s.start_task(a, 0).unwrap();
            s.pause_main(15 * MIN).unwrap();
            s.set_theme(ThemeMode::Light).unwrap();
        }
        let s = Store::open(&path).unwrap();
        let state = snap(&s, 20 * MIN);
        assert_eq!(state.today_ms(), 15 * MIN);
        assert_eq!(state.tasks.len(), 1);
        assert_eq!(s.settings().unwrap().theme, ThemeMode::Light);
        drop(s);
        let _ = std::fs::remove_file(&path);
    }
}
