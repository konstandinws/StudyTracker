use serde::{Deserialize, Serialize};

use crate::time::Millis;

/// Thème choisi par l'utilisateur. `System` suit le réglage de Windows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::System => "system",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" => Some(ThemeMode::System),
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            _ => None,
        }
    }
}

/// Total d'un jour, pour la heatmap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTotal {
    /// "2026-11-06"
    pub day: String,
    pub total_ms: Millis,
}

/// Temps passé sur une tâche un jour donné.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTask {
    pub title: String,
    pub ms: Millis,
}

/// Résumé d'un jour : total, et tâches de la plus longue à la plus courte.
/// Le temps passé sans tâche compte dans le total mais n'apparaît pas dans la liste.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayDetail {
    pub day: String,
    pub total_ms: Millis,
    pub tasks: Vec<DayTask>,
}

/// Résumé de plusieurs jours (un mois de l'historique…) : total, et temps de chaque
/// tâche sur toute la plage, sous son nom le plus récent, de la plus longue à la plus courte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RangeDetail {
    /// Premier et dernier jour inclus ("2026-11-01", "2026-11-30").
    pub from: String,
    pub to: String,
    pub total_ms: Millis,
    pub tasks: Vec<DayTask>,
}

/// Un son : une vidéo YouTube, ou un contenu Spotify (titre, album, playlist, podcast…).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackView {
    pub id: i64,
    /// Liste du son : une playlist, ou `None` pour « Mes sons ».
    pub playlist_id: Option<i64>,
    /// « youtube:<id> », « spotify:track:<id> », « spotify:album:<id> »…
    pub uri: String,
    pub title: String,
    /// Chaîne YouTube (vide pour Spotify, qui ne la donne pas).
    pub author: String,
    /// Image donnée par la source (Spotify). `None` : déduite de l'URI (YouTube).
    pub thumbnail_url: Option<String>,
    /// Durée, connue après la première lecture (`None` avant, ou pour un direct).
    pub duration_ms: Option<Millis>,
}

/// Une playlist créée par l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistView {
    pub id: i64,
    pub name: String,
}

/// Toute la musique : les playlists, et les sons de toutes les listes (« Mes sons » compris).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Music {
    pub playlists: Vec<PlaylistView>,
    /// Par liste (« Mes sons » d'abord), dans l'ordre d'ajout.
    pub tracks: Vec<TrackView>,
}

/// Réglages de l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub theme: ThemeMode,
}

/// Une tâche telle que l'interface l'affiche.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskView {
    pub id: i64,
    pub title: String,
    pub done: bool,
    /// Temps total passé sur la tâche, segment en cours exclu.
    pub closed_ms: Millis,
    /// Projet de la tâche, s'il y en a un.
    pub project_id: Option<i64>,
}

/// Un élément de la liste principale : une tâche sans projet, ou un projet (son dossier).
/// En JSON : `{ "kind": "task", "id": 3 }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "lowercase")]
pub enum Item {
    Task(i64),
    Project(i64),
}

/// Un projet tel que l'interface l'affiche. Ses tâches sont dans `Snapshot::tasks`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    pub id: i64,
    pub name: String,
    pub description: String,
    /// Création du projet = son début.
    pub created_at: Millis,
    /// Temps passé sur ses tâches (supprimées comprises), segment en cours exclu.
    pub closed_ms: Millis,
}

/// État complet envoyé à l'interface.
///
/// Les durées « en cours » ne sont pas figées ici : l'interface les calcule
/// avec `maintenant − running_since`, ce qui évite toute dérive du chrono.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Heure à laquelle cet état a été calculé.
    pub now: Millis,
    /// Début (inclus) et fin (exclue) du jour local affiché.
    pub day_start: Millis,
    pub day_end: Millis,
    /// Le chrono principal tourne.
    pub running: bool,
    /// Début du segment en cours, si le chrono tourne.
    pub running_since: Option<Millis>,
    /// Tâche lancée, ou tâche mise en pause avec le chrono.
    pub current_task_id: Option<i64>,
    /// Temps du jour, segment en cours exclu.
    pub today_closed_ms: Millis,
    pub tasks: Vec<TaskView>,
    /// Projets, dans l'ordre choisi (un nouveau projet arrive en tête).
    pub projects: Vec<ProjectView>,
    /// Liste principale dans l'ordre affiché : projets et tâches sans projet mêlés,
    /// puis les tâches sans projet terminées.
    pub root: Vec<Item>,
}

impl Snapshot {
    /// Temps d'étude du jour à l'instant `now`, segment en cours compris.
    pub fn today_ms(&self) -> Millis {
        let open = match (self.running, self.running_since) {
            (true, Some(since)) => (self.now - since.max(self.day_start)).max(0),
            _ => 0,
        };
        self.today_closed_ms + open
    }

    /// Temps total d'une tâche à l'instant `now`, segment en cours compris.
    pub fn task_ms(&self, id: i64) -> Option<Millis> {
        let task = self.tasks.iter().find(|t| t.id == id)?;
        let open = match (self.running, self.running_since, self.current_task_id) {
            (true, Some(since), Some(current)) if current == id => (self.now - since).max(0),
            _ => 0,
        };
        Some(task.closed_ms + open)
    }

    /// Temps total d'un projet à l'instant `now`, segment en cours compris.
    pub fn project_ms(&self, id: i64) -> Option<Millis> {
        let project = self.projects.iter().find(|p| p.id == id)?;
        let current_project = self
            .current_task_id
            .and_then(|task| self.tasks.iter().find(|t| t.id == task))
            .and_then(|task| task.project_id);
        let open = match (self.running, self.running_since) {
            (true, Some(since)) if current_project == Some(id) => (self.now - since).max(0),
            _ => 0,
        };
        Some(project.closed_ms + open)
    }
}
