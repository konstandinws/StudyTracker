//! Logique du Study Tracker, indépendante de toute interface.
//!
//! Le temps n'est jamais stocké comme un compteur : on enregistre des
//! segments `[début, fin]` (avec ou sans tâche) et chaque chrono est une
//! somme calculée. Le chrono principal ne s'arrête que sur pause.

mod error;
mod history;
mod model;
mod playlist;
mod schema;
mod store;
pub mod time;

pub use error::{Error, Result};
pub use model::{
    DayDetail, DayTask, DayTotal, Item, Music, PlaylistView, ProjectView, RangeDetail, Settings,
    Snapshot, TaskView, ThemeMode, TrackView,
};
pub use store::Store;
pub use time::Millis;
