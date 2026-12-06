// Appels vers le cœur Rust. Chaque commande renvoie le nouvel état complet.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  DayDetail,
  DayTotal,
  Item,
  Music,
  RangeDetail,
  SearchResult,
  Settings,
  Snapshot,
  ThemeMode,
} from './types';

export const api = {
  getState: () => invoke<Snapshot>('get_state'),

  startMain: () => invoke<Snapshot>('start_main'),
  pauseMain: () => invoke<Snapshot>('pause_main'),

  startTask: (id: number) => invoke<Snapshot>('start_task', { id }),
  stopTask: () => invoke<Snapshot>('stop_task'),
  /** Ajoute une tâche, dans un projet si `projectId` est donné. */
  addTask: (title: string, projectId?: number) =>
    invoke<Snapshot>('add_task', { title, projectId }),
  renameTask: (id: number, title: string) => invoke<Snapshot>('rename_task', { id, title }),
  setTaskDone: (id: number, done: boolean) => invoke<Snapshot>('set_task_done', { id, done }),
  deleteTask: (id: number) => invoke<Snapshot>('delete_task', { id }),
  /** Range les éléments d'un groupe dans cet ordre : les tâches d'un projet,
   *  ou la liste principale (dossiers et tâches sans projet). */
  reorder: (items: Item[]) => invoke<Snapshot>('reorder_items', { items }),
  /** Range une tâche dans un projet (null = liste principale) ; `order` = nouvel ordre de ce groupe. */
  moveTask: (id: number, projectId: number | null, order: Item[]) =>
    invoke<Snapshot>('move_task', { id, projectId, order }),

  /** Crée un projet avec ses premières tâches. Il commence maintenant. */
  createProject: (name: string, description: string, tasks: string[]) =>
    invoke<Snapshot>('create_project', { name, description, tasks }),
  updateProject: (id: number, name: string, description: string) =>
    invoke<Snapshot>('update_project', { id, name, description }),
  /** Supprime le projet et ses tâches (leur temps reste dans l'historique). */
  deleteProject: (id: number) => invoke<Snapshot>('delete_project', { id }),

  // Musique : chaque commande renvoie toute la musique à jour (playlists et sons).
  getMusic: () => invoke<Music>('get_music'),
  createPlaylist: (name: string) => invoke<Music>('create_playlist', { name }),
  renamePlaylist: (id: number, name: string) => invoke<Music>('rename_playlist', { id, name }),
  /** Supprime la playlist et ses sons. */
  deletePlaylist: (id: number) => invoke<Music>('delete_playlist', { id }),
  /** `playlistId` null : « Mes sons ». */
  addTrack: (
    playlistId: number | null,
    uri: string,
    title: string,
    author: string,
    thumbnailUrl: string | null,
  ) => invoke<Music>('add_track', { playlistId, uri, title, author, thumbnailUrl }),
  deleteTrack: (id: number) => invoke<Music>('delete_track', { id }),
  /** Range les sons d'une liste (`playlistId` null : « Mes sons ») dans l'ordre de `ids`. */
  reorderTracks: (playlistId: number | null, ids: number[]) =>
    invoke<Music>('reorder_tracks', { playlistId, ids }),
  setTrackDuration: (id: number, durationMs: number) =>
    invoke<Music>('set_track_duration', { id, durationMs }),
  /** Vidéos YouTube qui correspondent à un titre (la recherche passe par Rust). */
  searchYouTube: (query: string) => invoke<SearchResult[]>('search_youtube', { query }),
  /** Fenêtre de connexion à Spotify (titres en entier au lieu d'extraits de 30 s). */
  openSpotifyLogin: () => invoke<void>('open_spotify_login'),
  /** La fenêtre de connexion à Spotify vient d'être fermée. */
  onSpotifyLoginClosed: (handler: () => void): Promise<UnlistenFn> =>
    listen('spotify-login-closed', () => handler()),

  /** `music` : la playlist n'est pas vide, le mode mini montre aussi la musique (fenêtre plus haute). */
  setMiniMode: (on: boolean, music: boolean) => invoke<void>('set_mini_mode', { on, music }),
  setMiniMusic: (music: boolean) => invoke<void>('set_mini_music', { music }),
  getMiniMode: () => invoke<boolean>('get_mini_mode'),

  /** Totaux des jours entre `from` et `to` inclus ("2026-08-07"). */
  getHistory: (from: string, to: string) => invoke<DayTotal[]>('get_history', { from, to }),
  getHistoryYears: () => invoke<number[]>('get_history_years'),
  getDayDetail: (day: string) => invoke<DayDetail>('get_day_detail', { day }),
  /** Total et temps par tâche des jours entre `from` et `to` inclus (un mois…). */
  getRangeDetail: (from: string, to: string) =>
    invoke<RangeDetail>('get_range_detail', { from, to }),

  getSettings: () => invoke<Settings>('get_settings'),
  setTheme: (theme: ThemeMode) => invoke<Settings>('set_theme', { theme }),

  /** Prévenu à chaque changement, quelle que soit la fenêtre qui l'a causé. */
  onStateChanged: (handler: (snapshot: Snapshot) => void): Promise<UnlistenFn> =>
    listen<Snapshot>('state-changed', (event) => handler(event.payload)),
  onSettingsChanged: (handler: (settings: Settings) => void): Promise<UnlistenFn> =>
    listen<Settings>('settings-changed', (event) => handler(event.payload)),
  /** Un ou plusieurs jours viennent d'être figés (après minuit). */
  onHistoryChanged: (handler: () => void): Promise<UnlistenFn> =>
    listen('history-changed', () => handler()),
};
