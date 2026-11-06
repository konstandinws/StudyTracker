//! Mode mini : la même fenêtre devient un petit rectangle sans bordure,
//! toujours au premier plan. On retient sa taille et sa position d'avant
//! pour la restaurer à l'identique.

use std::sync::Mutex;

use tauri::{LogicalSize, PhysicalPosition, PhysicalSize, State, WebviewWindow};

const MINI_SIZE: LogicalSize<f64> = LogicalSize {
    width: 250.0,
    height: 90.0,
};
const FULL_MIN_SIZE: LogicalSize<f64> = LogicalSize {
    width: 360.0,
    height: 420.0,
};

#[derive(Default)]
pub struct MiniState {
    /// Taille et position de la grande fenêtre, tant que le mode mini est actif.
    saved: Mutex<Option<(PhysicalSize<u32>, PhysicalPosition<i32>)>>,
}

#[tauri::command]
pub fn set_mini_mode(
    window: WebviewWindow,
    mini: State<'_, MiniState>,
    on: bool,
) -> Result<(), String> {
    apply(&window, &mini, on).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_mini_mode(mini: State<'_, MiniState>) -> bool {
    mini.saved.lock().map(|saved| saved.is_some()).unwrap_or(false)
}

fn apply(window: &WebviewWindow, mini: &MiniState, on: bool) -> tauri::Result<()> {
    let mut saved = mini.saved.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if on {
        if saved.is_none() {
            *saved = Some((window.inner_size()?, window.outer_position()?));
        }
        window.set_min_size(None::<LogicalSize<f64>>)?;
        window.set_resizable(false)?;
        window.set_decorations(false)?;
        window.set_always_on_top(true)?;
        window.set_size(MINI_SIZE)?;
    } else {
        window.set_always_on_top(false)?;
        window.set_decorations(true)?;
        window.set_resizable(true)?;
        if let Some((size, position)) = saved.take() {
            window.set_size(size)?;
            window.set_position(position)?;
        }
        window.set_min_size(Some(FULL_MIN_SIZE))?;
    }
    Ok(())
}
