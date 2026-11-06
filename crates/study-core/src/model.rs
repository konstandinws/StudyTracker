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
}
