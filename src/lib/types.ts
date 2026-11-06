// Miroir des structures Rust de `study-core` (model.rs).
// Plus tard : générées automatiquement avec tauri-specta.

export interface TaskView {
  id: number;
  title: string;
  done: boolean;
  /** Temps total de la tâche, segment en cours exclu (ms). */
  closedMs: number;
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
}
