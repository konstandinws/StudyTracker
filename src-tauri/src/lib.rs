//! Coquille Tauri : expose le cœur (`study-core`) à l'interface.
//!
//! Chaque commande modifie l'état, puis renvoie le nouvel état et le diffuse
//! à toutes les fenêtres avec l'événement `state-changed`.

mod window;

use std::sync::Mutex;
use std::time::Duration;

use study_core::time::now_ms;
use study_core::{
    DayDetail, DayTotal, Item, Millis, Settings, Snapshot, Store, ThemeMode, TrackView,
};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};

const STATE_CHANGED: &str = "state-changed";
const SETTINGS_CHANGED: &str = "settings-changed";
const HISTORY_CHANGED: &str = "history-changed";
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

/// Ajoute une tâche, dans un projet si `project_id` est donné.
#[tauri::command]
fn add_task(
    app: AppHandle,
    state: State<'_, AppState>,
    title: String,
    project_id: Option<i64>,
) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, now| {
        match project_id {
            Some(project) => store.add_project_task(project, &title, now),
            None => store.add_task(&title, now),
        }
        .map(|_| ())
    })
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

/// Range les éléments d'un groupe dans l'ordre donné (glisser-déposer) : les tâches
/// d'un projet, ou la liste principale (dossiers et tâches sans projet mêlés).
#[tauri::command]
fn reorder_items(
    app: AppHandle,
    state: State<'_, AppState>,
    items: Vec<Item>,
) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, _| store.reorder(&items))
}

/// Range une tâche dans un projet (ou dans la liste principale), à la place donnée par `order`.
#[tauri::command]
fn move_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    project_id: Option<i64>,
    order: Vec<Item>,
) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, _| store.move_task(id, project_id, &order))
}

#[tauri::command]
fn delete_task(app: AppHandle, state: State<'_, AppState>, id: i64) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, now| store.delete_task(id, now))
}

/// Crée un projet avec ses premières tâches. Il commence maintenant.
#[tauri::command]
fn create_project(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    description: String,
    tasks: Vec<String>,
) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, now| {
        store.create_project(&name, &description, &tasks, now).map(|_| ())
    })
}

#[tauri::command]
fn update_project(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    name: String,
    description: String,
) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, _| store.update_project(id, &name, &description))
}

/// Supprime un projet et ses tâches (leur temps reste dans l'historique).
#[tauri::command]
fn delete_project(app: AppHandle, state: State<'_, AppState>, id: i64) -> CmdResult<Snapshot> {
    mutate(&app, &state, |store, now| store.delete_project(id, now))
}

// ---------- Playlist : chaque commande renvoie la playlist à jour ----------

#[tauri::command]
fn get_playlist(state: State<'_, AppState>) -> CmdResult<Vec<TrackView>> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.playlist().map_err(|e| e.to_string())
}

/// Ajoute une vidéo YouTube (titre et chaîne lus par l'interface avec oEmbed).
#[tauri::command]
fn add_track(
    state: State<'_, AppState>,
    video_id: String,
    title: String,
    author: String,
) -> CmdResult<Vec<TrackView>> {
    let mut store = state.store.lock().map_err(|e| e.to_string())?;
    store
        .add_track(&video_id, &title, &author, now_ms())
        .map_err(|e| e.to_string())?;
    store.playlist().map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_track(state: State<'_, AppState>, id: i64) -> CmdResult<Vec<TrackView>> {
    let mut store = state.store.lock().map_err(|e| e.to_string())?;
    store.delete_track(id).map_err(|e| e.to_string())?;
    store.playlist().map_err(|e| e.to_string())
}

/// Durée d'une vidéo, apprise par le lecteur.
#[tauri::command]
fn set_track_duration(
    state: State<'_, AppState>,
    id: i64,
    duration_ms: Millis,
) -> CmdResult<Vec<TrackView>> {
    let mut store = state.store.lock().map_err(|e| e.to_string())?;
    store
        .set_track_duration(id, duration_ms)
        .map_err(|e| e.to_string())?;
    store.playlist().map_err(|e| e.to_string())
}

/// Totaux des jours entre `from` et `to` inclus ("2026-08-07"), pour la heatmap.
#[tauri::command]
fn get_history(state: State<'_, AppState>, from: String, to: String) -> CmdResult<Vec<DayTotal>> {
    let mut store = state.store.lock().map_err(|e| e.to_string())?;
    let now = now_ms();
    store.commit_pending_days(now).map_err(|e| e.to_string())?;
    store.history(now, &from, &to).map_err(|e| e.to_string())
}

/// Années qui contiennent de l'étude (l'année en cours toujours comprise).
#[tauri::command]
fn get_history_years(state: State<'_, AppState>) -> CmdResult<Vec<i32>> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.history_years(now_ms()).map_err(|e| e.to_string())
}

/// Résumé d'un jour ("2026-11-06") : total et temps par tâche.
#[tauri::command]
fn get_day_detail(state: State<'_, AppState>, day: String) -> CmdResult<DayDetail> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.day_detail(&day, now_ms()).map_err(|e| e.to_string())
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

/// Toutes les 30 s :
/// - note un signe de vie (en cas de crash, le temps compté s'arrête là) ;
/// - fige les jours terminés : c'est le « commit » de minuit.
fn spawn_heartbeat(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            let committed = match app.state::<AppState>().store.lock() {
                Ok(mut store) => {
                    let now = now_ms();
                    let _ = store.heartbeat(now);
                    store.commit_pending_days(now).unwrap_or(0)
                }
                Err(_) => 0,
            };
            if committed > 0 {
                let _ = app.emit(HISTORY_CHANGED, ());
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
            // Rattrapage : fige les jours passés pendant que l'app était fermée.
            store.commit_pending_days(now_ms())?;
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
            reorder_items,
            delete_task,
            move_task,
            create_project,
            update_project,
            delete_project,
            get_playlist,
            add_track,
            delete_track,
            set_track_duration,
            get_history,
            get_history_years,
            get_day_detail,
            get_settings,
            set_theme,
            window::set_mini_mode,
            window::set_mini_music,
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
