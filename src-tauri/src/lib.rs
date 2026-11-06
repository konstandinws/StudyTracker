//! Coquille Tauri : expose le cœur (`study-core`) à l'interface.
//!
//! Chaque commande modifie l'état, puis renvoie le nouvel état et le diffuse
//! à toutes les fenêtres avec l'événement `state-changed`.

mod window;

use std::sync::Mutex;
use std::time::Duration;

use study_core::time::now_ms;
use study_core::{Millis, Settings, Snapshot, Store, ThemeMode};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};

const STATE_CHANGED: &str = "state-changed";
const SETTINGS_CHANGED: &str = "settings-changed";
const HEARTBEAT_EVERY: Duration = Duration::from_secs(30);

struct AppState {
    store: Mutex<Store>,
}

type CmdResult<T> = Result<T, String>;

/// Applique une modification, puis renvoie et diffuse le nouvel état.
fn mutate(
    app: &AppHandle,
    state: &State<'_, AppState>,
    change: impl FnOnce(&mut Store, Millis) -> study_core::Result<()>,
) -> CmdResult<Snapshot> {
    let mut store = state.store.lock().map_err(|e| e.to_string())?;
    let now = now_ms();
    change(&mut store, now).map_err(|e| e.to_string())?;
    let snapshot = store.snapshot(now).map_err(|e| e.to_string())?;
    let _ = app.emit(STATE_CHANGED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn get_state(state: State<'_, AppState>) -> CmdResult<Snapshot> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.snapshot(now_ms()).map_err(|e| e.to_string())
}

#[tauri::command]
fn start_main(app: AppHandle, state: State<'_, AppState>) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, now| store.start_main(now))
}

#[tauri::command]
fn pause_main(app: AppHandle, state: State<'_, AppState>) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, now| store.pause_main(now))
}

#[tauri::command]
fn start_task(app: AppHandle, state: State<'_, AppState>, id: i64) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, now| store.start_task(id, now))
}

#[tauri::command]
fn stop_task(app: AppHandle, state: State<'_, AppState>) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, now| store.stop_task(now))
}

#[tauri::command]
fn add_task(app: AppHandle, state: State<'_, AppState>, title: String) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, now| store.add_task(&title, now).map(|_| ()))
}

#[tauri::command]
fn rename_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    title: String,
) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, _| store.rename_task(id, &title))
}

#[tauri::command]
fn set_task_done(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    done: bool,
) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, now| store.set_task_done(id, done, now))
}

#[tauri::command]
fn delete_task(app: AppHandle, state: State<'_, AppState>, id: i64) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, now| store.delete_task(id, now))
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> CmdResult<Settings> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn set_theme(app: AppHandle, state: State<'_, AppState>, theme: ThemeMode) -> CmdResult<Settings> {
    let settings = {
        let mut store = state.store.lock().map_err(|e| e.to_string())?;
        store.set_theme(theme).map_err(|e| e.to_string())?;
        store.settings().map_err(|e| e.to_string())?
    };
    apply_window_theme(&app, theme);
    let _ = app.emit(SETTINGS_CHANGED, &settings);
    Ok(settings)
}

/// Passe aussi la barre de titre Windows en clair ou en sombre.
fn apply_window_theme(app: &AppHandle, theme: ThemeMode) {
    let native = match theme {
        ThemeMode::System => None,
        ThemeMode::Light => Some(tauri::Theme::Light),
        ThemeMode::Dark => Some(tauri::Theme::Dark),
    };
    for window in app.webview_windows().values() {
        let _ = window.set_theme(native);
    }
}

/// Note un signe de vie toutes les 30 s : en cas de crash, le temps
/// compté s'arrête au dernier signe de vie au lieu de courir jusqu'au relancement.
fn spawn_heartbeat(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            if let Ok(store) = app.state::<AppState>().store.lock() {
                let _ = store.heartbeat(now_ms());
            }
            std::thread::sleep(HEARTBEAT_EVERY);
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let mut store = Store::open(data_dir.join("study-tracker.db"))?;
            store.recover(now_ms())?;
            apply_window_theme(app.handle(), store.settings()?.theme);
            app.manage(AppState {
                store: Mutex::new(store),
            });
            app.manage(window::MiniState::default());
            spawn_heartbeat(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            start_main,
            pause_main,
            start_task,
            stop_task,
            add_task,
            rename_task,
            set_task_done,
            delete_task,
            get_settings,
            set_theme,
            window::set_mini_mode,
            window::get_mini_mode,
        ])
        .build(tauri::generate_context!())
        .expect("impossible de démarrer l'application")
        .run(|app, event| {
            // Fermer l'app met le chrono en pause : le temps app fermée ne compte pas.
            if let RunEvent::Exit = event {
                if let Some(state) = app.try_state::<AppState>() {
                    if let Ok(mut store) = state.store.lock() {
                        let _ = store.pause_main(now_ms());
                    }
                }
            }
        });
}
