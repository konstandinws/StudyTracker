//! Coquille Tauri : expose le cœur (`study-core`) à l'interface.
//!
//! Chaque commande modifie l'état, puis renvoie le nouvel état et le diffuse
//! à toutes les fenêtres avec l'événement `state-changed`.

mod window;
mod youtube;

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use study_core::time::now_ms;
use study_core::{
    DayDetail, DayTotal, Item, Millis, Music, RangeDetail, Settings, Snapshot, Store, ThemeMode,
};
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};

const STATE_CHANGED: &str = "state-changed";
const SETTINGS_CHANGED: &str = "settings-changed";
const HISTORY_CHANGED: &str = "history-changed";
const SPOTIFY_LOGIN_CLOSED: &str = "spotify-login-closed";
const SPOTIFY_LOGIN_WINDOW: &str = "spotify-login";
/// La fenêtre de l'app (tauri.conf.json).
const MAIN_WINDOW: &str = "main";
const SPOTIFY_LOGIN_URL: &str = "https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F";
const HEARTBEAT_EVERY: Duration = Duration::from_secs(30);

struct AppState {
    store: Mutex<Store>,
}

type CmdResult<T> = Result<T, String>;

/// Prend la base pour lire ou changer le temps. Note d'abord un signe de vie : si le PC
/// sort de veille, le chrono est mis en pause au dernier signe de vie (la veille ne compte
/// pas) et toutes les fenêtres en sont prévenues. Sans ça, une pause juste après le réveil
/// compterait toute la veille.
fn lock_awake<'a>(app: &AppHandle, state: &'a AppState) -> CmdResult<MutexGuard<'a, Store>> {
    let mut store = state.store.lock().map_err(|e| e.to_string())?;
    let now = now_ms();
    if store.heartbeat(now).map_err(|e| e.to_string())?
        && let Ok(snapshot) = store.snapshot(now)
    {
        let _ = app.emit(STATE_CHANGED, &snapshot);
    }
    Ok(store)
}

/// Applique une modification, puis renvoie et diffuse le nouvel état.
fn mutate(
    app: &AppHandle,
    state: &State<'_, AppState>,
    change: impl FnOnce(&mut Store, Millis) -> study_core::Result<()>,
) -> CmdResult<Snapshot> {
    let mut store = lock_awake(app, state)?;
    let now = now_ms();
    change(&mut store, now).map_err(|e| e.to_string())?;
    let snapshot = store.snapshot(now).map_err(|e| e.to_string())?;
    let _ = app.emit(STATE_CHANGED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn get_state(app: AppHandle, state: State<'_, AppState>) -> CmdResult<Snapshot> {
    let store = lock_awake(&app, &state)?;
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

// ---------- Musique : chaque commande renvoie toute la musique à jour ----------

/// Applique une modification de la musique, puis renvoie les playlists et les sons.
fn change_music(
    state: &State<'_, AppState>,
    change: impl FnOnce(&mut Store) -> study_core::Result<()>,
) -> CmdResult<Music> {
    let mut store = state.store.lock().map_err(|e| e.to_string())?;
    change(&mut store).map_err(|e| e.to_string())?;
    store.music().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_music(state: State<'_, AppState>) -> CmdResult<Music> {
    change_music(&state, |_| Ok(()))
}

#[tauri::command]
fn create_playlist(state: State<'_, AppState>, name: String) -> CmdResult<Music> {
    change_music(&state, |store| store.create_playlist(&name, now_ms()).map(|_| ()))
}

#[tauri::command]
fn rename_playlist(state: State<'_, AppState>, id: i64, name: String) -> CmdResult<Music> {
    change_music(&state, |store| store.rename_playlist(id, &name))
}

/// Supprime une playlist et ses sons.
#[tauri::command]
fn delete_playlist(state: State<'_, AppState>, id: i64) -> CmdResult<Music> {
    change_music(&state, |store| store.delete_playlist(id))
}

/// Ajoute un son à une liste (`playlist_id` absent : « Mes sons »).
/// Titre, chaîne et image sont lus par l'interface (oEmbed de YouTube ou de Spotify).
#[tauri::command]
fn add_track(
    state: State<'_, AppState>,
    playlist_id: Option<i64>,
    uri: String,
    title: String,
    author: String,
    thumbnail_url: Option<String>,
) -> CmdResult<Music> {
    change_music(&state, |store| {
        store
            .add_track(playlist_id, &uri, &title, &author, thumbnail_url.as_deref(), now_ms())
            .map(|_| ())
    })
}

#[tauri::command]
fn delete_track(state: State<'_, AppState>, id: i64) -> CmdResult<Music> {
    change_music(&state, |store| store.delete_track(id))
}

/// Range les sons d'une liste dans l'ordre donné (`playlist_id` absent : « Mes sons »).
#[tauri::command]
fn reorder_tracks(
    state: State<'_, AppState>,
    playlist_id: Option<i64>,
    ids: Vec<i64>,
) -> CmdResult<Music> {
    change_music(&state, |store| store.reorder_tracks(playlist_id, &ids))
}

/// Durée d'un son, apprise par le lecteur.
#[tauri::command]
fn set_track_duration(state: State<'_, AppState>, id: i64, duration_ms: Millis) -> CmdResult<Music> {
    change_music(&state, |store| store.set_track_duration(id, duration_ms))
}

/// Ouvre la page de connexion de Spotify dans une fenêtre à part. Connecté, le lecteur
/// Spotify joue les titres en entier (sinon : extraits de 30 s). Cette fenêtre n'a accès
/// à aucune commande de l'app. À sa fermeture, l'interface recharge le lecteur Spotify.
#[tauri::command]
fn open_spotify_login(app: AppHandle) -> CmdResult<()> {
    if let Some(window) = app.get_webview_window(SPOTIFY_LOGIN_WINDOW) {
        return window.set_focus().map_err(|e| e.to_string());
    }
    let url = SPOTIFY_LOGIN_URL.parse().map_err(|e| format!("{e}"))?;
    let window = WebviewWindowBuilder::new(&app, SPOTIFY_LOGIN_WINDOW, WebviewUrl::External(url))
        .title("Connexion à Spotify")
        .inner_size(480.0, 720.0)
        .center()
        .build()
        .map_err(|e| e.to_string())?;
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            let _ = handle.emit(SPOTIFY_LOGIN_CLOSED, ());
        }
    });
    Ok(())
}

/// Totaux des jours entre `from` et `to` inclus ("2026-08-07"), pour la heatmap.
#[tauri::command]
fn get_history(
    app: AppHandle,
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> CmdResult<Vec<DayTotal>> {
    // La veille est retirée avant de figer les jours : sinon elle resterait dans l'historique.
    let mut store = lock_awake(&app, &state)?;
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
fn get_day_detail(app: AppHandle, state: State<'_, AppState>, day: String) -> CmdResult<DayDetail> {
    let store = lock_awake(&app, &state)?;
    store.day_detail(&day, now_ms()).map_err(|e| e.to_string())
}

/// Résumé des jours entre `from` et `to` inclus (un mois de l'historique) : total et temps par tâche.
#[tauri::command]
fn get_range_detail(
    app: AppHandle,
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> CmdResult<RangeDetail> {
    let mut store = lock_awake(&app, &state)?;
    let now = now_ms();
    store.commit_pending_days(now).map_err(|e| e.to_string())?;
    store.range_detail(&from, &to, now).map_err(|e| e.to_string())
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
/// - note un signe de vie (en cas de crash ou de mise en veille, le temps compté s'arrête là) ;
/// - fige les jours terminés : c'est le « commit » de minuit.
fn spawn_heartbeat(app: AppHandle) {
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        loop {
            let committed = match lock_awake(&app, &state) {
                Ok(mut store) => store.commit_pending_days(now_ms()).unwrap_or(0),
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
        // Mises à jour : l'interface lit latest.json (tauri.conf.json → plugins.updater).
        .plugin(tauri_plugin_updater::Builder::new().build())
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
            get_music,
            create_playlist,
            rename_playlist,
            delete_playlist,
            add_track,
            delete_track,
            reorder_tracks,
            set_track_duration,
            open_spotify_login,
            youtube::search_youtube,
            get_history,
            get_history_years,
            get_day_detail,
            get_range_detail,
            get_settings,
            set_theme,
            window::set_mini_mode,
            window::set_mini_music,
            window::get_mini_mode,
        ])
        .build(tauri::generate_context!())
        .expect("impossible de démarrer l'application")
        .run(|app, event| match event {
            // Fermeture en mode mini : on retient la place de la petite fenêtre.
            RunEvent::WindowEvent {
                label,
                event: WindowEvent::CloseRequested { .. },
                ..
            } if label == MAIN_WINDOW => {
                if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                    window::before_close(&window);
                }
            }
            // Fermer l'app met le chrono en pause : le temps app fermée ne compte pas.
            RunEvent::Exit => {
                if let Some(state) = app.try_state::<AppState>()
                    && let Ok(mut store) = lock_awake(app, &state)
                {
                    let _ = store.pause_main(now_ms());
                }
            }
            _ => {}
        });
}
