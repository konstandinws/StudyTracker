//! Taille de la fenêtre et mode mini.
//!
//! La grande fenêtre a une taille fixe (non redimensionnable). Le mode mini
//! la transforme en petit rectangle sans bordure, toujours au premier plan,
//! à la place où il était la dernière fois (retenue même app fermée).
//! En sortant du mode mini, elle reprend sa taille fixe et sa position d'avant.

use std::sync::{Mutex, MutexGuard};

use tauri::{LogicalSize, Manager, PhysicalPosition, State, WebviewWindow};

use crate::AppState;

const MINI_SIZE: LogicalSize<f64> = LogicalSize {
    width: 250.0,
    height: 90.0,
};
/// Hauteur ajoutée au mode mini quand la playlist n'est pas vide :
/// miniature, titre et commandes de musique sous le chrono.
const MINI_MUSIC_HEIGHT: f64 = 64.0;
/// Le mode mini revient à sa dernière place seulement si ce point (depuis son coin
/// haut-gauche) est sur un écran branché ; sinon il s'ouvre sur place.
const VISIBLE_POINT: (i32, i32) = (40, 20);

/// Taille de la grande fenêtre : celle de tauri.conf.json, seul endroit où elle est écrite.
/// (Assez large pour que le total et le choix 3 / 6 / 12 mois tiennent sur une ligne.)
fn full_size(window: &WebviewWindow) -> Option<LogicalSize<f64>> {
    window
        .config()
        .app
        .windows
        .iter()
        .find(|config| config.label == window.label())
        .map(|config| LogicalSize::new(config.width, config.height))
}

fn mini_size(music: bool) -> LogicalSize<f64> {
    LogicalSize {
        width: MINI_SIZE.width,
        height: MINI_SIZE.height + if music { MINI_MUSIC_HEIGHT } else { 0.0 },
    }
}

#[derive(Default)]
pub struct MiniState {
    /// Position de la grande fenêtre, tant que le mode mini est actif.
    saved: Mutex<Option<PhysicalPosition<i32>>>,
}

impl MiniState {
    fn saved(&self) -> MutexGuard<'_, Option<PhysicalPosition<i32>>> {
        self.saved.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn active(&self) -> bool {
        self.saved().is_some()
    }
}

/// `music` : la playlist n'est pas vide, le mode mini montre aussi la musique.
#[tauri::command]
pub fn set_mini_mode(
    window: WebviewWindow,
    mini: State<'_, MiniState>,
    state: State<'_, AppState>,
    on: bool,
    music: bool,
) -> Result<(), String> {
    apply(&window, &mini, &state, on, music).map_err(|e| e.to_string())
}

/// En mode mini : agrandit ou réduit la fenêtre quand la musique apparaît ou disparaît.
#[tauri::command]
pub fn set_mini_music(
    window: WebviewWindow,
    mini: State<'_, MiniState>,
    music: bool,
) -> Result<(), String> {
    if mini.active() {
        window.set_size(mini_size(music)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn get_mini_mode(mini: State<'_, MiniState>) -> bool {
    mini.active()
}

/// L'app se ferme : en mode mini, on retient la place de la petite fenêtre.
pub fn before_close(window: &WebviewWindow) {
    let (Some(mini), Some(state)) = (window.try_state::<MiniState>(), window.try_state::<AppState>())
    else {
        return;
    };
    if mini.active()
        && let Ok(position) = window.outer_position()
    {
        remember(&state, position);
    }
}

fn apply(
    window: &WebviewWindow,
    mini: &MiniState,
    state: &AppState,
    on: bool,
    music: bool,
) -> tauri::Result<()> {
    let mut saved = mini.saved();
    if on {
        let entering = saved.is_none();
        if entering {
            *saved = Some(window.outer_position()?);
        }
        window.set_decorations(false)?;
        window.set_always_on_top(true)?;
        window.set_size(mini_size(music))?;
        if entering && let Some(position) = last_place(window, state) {
            window.set_position(position)?;
        }
    } else {
        if saved.is_some()
            && let Ok(position) = window.outer_position()
        {
            remember(state, position);
        }
        window.set_always_on_top(false)?;
        window.set_decorations(true)?;
        if let Some(size) = full_size(window) {
            window.set_size(size)?;
        }
        if let Some(position) = saved.take() {
            window.set_position(position)?;
        }
    }
    Ok(())
}

/// Retient la place du mode mini pour la prochaine fois.
fn remember(state: &AppState, position: PhysicalPosition<i32>) {
    if let Ok(mut store) = state.store.lock() {
        let _ = store.set_mini_position(position.x, position.y);
    }
}

/// Dernière place du mode mini, si elle est encore sur un écran branché.
fn last_place(window: &WebviewWindow, state: &AppState) -> Option<PhysicalPosition<i32>> {
    let (x, y) = state.store.lock().ok()?.mini_position().ok()??;
    let (px, py) = (x + VISIBLE_POINT.0, y + VISIBLE_POINT.1);
    let on_screen = window.available_monitors().ok()?.iter().any(|monitor| {
        let origin = monitor.position();
        let size = monitor.size();
        (origin.x..origin.x + size.width as i32).contains(&px)
            && (origin.y..origin.y + size.height as i32).contains(&py)
    });
    on_screen.then_some(PhysicalPosition::new(x, y))
}
