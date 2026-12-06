// Miroir des structures Rust de `study-core` (model.rs).
// Plus tard : générées automatiquement avec tauri-specta.

export interface TaskView {
  id: number;
  title: string;
  done: boolean;
  /** Temps total de la tâche, segment en cours exclu (ms). */
  closedMs: number;
  /** Projet de la tâche, s'il y en a un. */
  projectId: number | null;
}

/** Un élément de la liste principale : une tâche sans projet, ou un projet (son dossier). */
export interface Item {
  kind: 'task' | 'project';
  id: number;
}

/** Un projet. Ses tâches sont dans `Snapshot.tasks` (même `projectId`). */
export interface ProjectView {
  id: number;
  name: string;
  description: string;
  /** Création du projet = son début (ms). */
  createdAt: number;
  /** Temps passé sur ses tâches, segment en cours exclu (ms). */
  closedMs: number;
}

/** Total d'un jour, pour la heatmap. */
export interface DayTotal {
  /** "2026-11-06" */
  day: string;
  totalMs: number;
}

export interface DayTask {
  title: string;
  ms: number;
}

/** Résumé d'un jour. Le temps sans tâche compte dans le total, pas dans la liste. */
export interface DayDetail {
  day: string;
  totalMs: number;
  tasks: DayTask[];
}

/** Résumé de plusieurs jours (un mois de l'historique) : temps de chaque tâche
 *  sur toute la plage, sous son nom le plus récent. */
export interface RangeDetail {
  /** Premier et dernier jour inclus ("2026-11-01", "2026-11-30"). */
  from: string;
  to: string;
  totalMs: number;
  tasks: DayTask[];
}

/** Un son : une vidéo YouTube, ou un contenu Spotify (titre, album, playlist, podcast…). */
export interface TrackView {
  id: number;
  /** Liste du son : une playlist, ou null pour « Mes sons ». */
  playlistId: number | null;
  /** "youtube:<id>", "spotify:track:<id>", "spotify:album:<id>"… */
  uri: string;
  title: string;
  /** Chaîne YouTube (vide pour Spotify). */
  author: string;
  /** Image donnée par la source (Spotify). null : déduite de l'URI (YouTube). */
  thumbnailUrl: string | null;
  /** Durée, connue après la première lecture (null avant, ou pour un direct). */
  durationMs: number | null;
}

/** Une vidéo trouvée par la recherche YouTube. */
export interface SearchResult {
  videoId: string;
  title: string;
  /** Nom de la chaîne. */
  author: string;
  /** null pour un direct. */
  durationMs: number | null;
  live: boolean;
}

/** Une playlist créée par l'utilisateur. */
export interface PlaylistView {
  id: number;
  name: string;
}

/** Toute la musique : les playlists et les sons de toutes les listes. */
export interface Music {
  playlists: PlaylistView[];
  tracks: TrackView[];
}

/** "system" suit le réglage de Windows. */
export type ThemeMode = 'system' | 'light' | 'dark';

export interface Settings {
  theme: ThemeMode;
}

export interface Snapshot {
  now: number;
  /** Début (inclus) et fin (exclue) du jour local, en ms. */
  dayStart: number;
  dayEnd: number;
  running: boolean;
  /** Début du segment en cours, si le chrono tourne. */
  runningSince: number | null;
  /** Tâche lancée, ou tâche mise en pause avec le chrono. */
  currentTaskId: number | null;
  /** Temps du jour, segment en cours exclu (ms). */
  todayClosedMs: number;
  tasks: TaskView[];
  /** Dans l'ordre choisi (un nouveau projet arrive en tête). */
  projects: ProjectView[];
  /** Liste principale dans l'ordre affiché : dossiers et tâches sans projet mêlés,
   *  puis les tâches sans projet terminées. */
  root: Item[];
}
