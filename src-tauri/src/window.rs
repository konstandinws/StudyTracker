//! Taille de la fenêtre et mode mini.
//!
//! La grande fenêtre a une taille fixe (non redimensionnable). Le mode mini
//! la transforme en petit rectangle sans bordure, toujours au premier plan ;
//! en sortant du mode mini, elle reprend sa taille fixe et sa position d'avant.

use std::sync::Mutex;

use tauri::{LogicalSize, PhysicalPosition, State, WebviewWindow};

/// Taille de la grande fenêtre (identique à tauri.conf.json).
/// Assez large pour que le total et le choix 3 / 6 / 12 mois tiennent sur une ligne.
const FULL_SIZE: LogicalSize<f64> = LogicalSize {
    width: 560.0,
    height: 680.0,
};
const MINI_SIZE: LogicalSize<f64> = LogicalSize {
    width: 250.0,
    height: 90.0,
};
/// Hauteur ajoutée au mode mini quand la playlist n'est pas vide :
/// miniature, titre et commandes de musique sous le chrono.
const MINI_MUSIC_HEIGHT: f64 = 64.0;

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

/// `music` : la playlist n'est pas vide, le mode mini montre aussi la musique.
#[tauri::command]
pub fn set_mini_mode(
    window: WebviewWindow,
    mini: State<'_, MiniState>,
    on: bool,
    music: bool,
) -> Result<(), String> {
    apply(&window, &mini, on, music).map_err(|e| e.to_string())
}

/// En mode mini : agrandit ou réduit la fenêtre quand la musique apparaît ou disparaît.
#[tauri::command]
pub fn set_mini_music(
    window: WebviewWindow,
    mini: State<'_, MiniState>,
    music: bool,
) -> Result<(), String> {
    let active = mini.saved.lock().map(|saved| saved.is_some()).unwrap_or(false);
    if active {
        window.set_size(mini_size(music)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn get_mini_mode(mini: State<'_, MiniState>) -> bool {
    mini.saved.lock().map(|saved| saved.is_some()).unwrap_or(false)
}

fn apply(window: &WebviewWindow, mini: &MiniState, on: bool, music: bool) -> tauri::Result<()> {
    let mut saved = mini.saved.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if on {
        if saved.is_none() {
            *saved = Some(window.outer_position()?);
        }
        window.set_decorations(false)?;
        window.set_always_on_top(true)?;
        window.set_size(mini_size(music))?;
    } else {
        window.set_always_on_top(false)?;
        window.set_decorations(true)?;
        window.set_size(FULL_SIZE)?;
        if let Some(position) = saved.take() {
            window.set_position(position)?;
        }
    }
    Ok(())
}
