// Appels vers le cœur Rust. Chaque commande renvoie le nouvel état complet.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { DayDetail, DayTotal, Settings, Snapshot, ThemeMode } from './types';

export const api = {
  getState: () => invoke<Snapshot>('get_state'),

  startMain: () => invoke<Snapshot>('start_main'),
  pauseMain: () => invoke<Snapshot>('pause_main'),

  startTask: (id: number) => invoke<Snapshot>('start_task', { id }),
  stopTask: () => invoke<Snapshot>('stop_task'),
  addTask: (title: string) => invoke<Snapshot>('add_task', { title }),
  renameTask: (id: number, title: string) => invoke<Snapshot>('rename_task', { id, title }),
  setTaskDone: (id: number, done: boolean) => invoke<Snapshot>('set_task_done', { id, done }),
  deleteTask: (id: number) => invoke<Snapshot>('delete_task', { id }),
  /** Range les tâches dans cet ordre. */
  reorderTasks: (ids: number[]) => invoke<Snapshot>('reorder_tasks', { ids }),

  setMiniMode: (on: boolean) => invoke<void>('set_mini_mode', { on }),
  getMiniMode: () => invoke<boolean>('get_mini_mode'),

  /** Totaux des jours entre `from` et `to` inclus ("2026-08-07"). */
  getHistory: (from: string, to: string) => invoke<DayTotal[]>('get_history', { from, to }),
  getHistoryYears: () => invoke<number[]>('get_history_years'),
  getDayDetail: (day: string) => invoke<DayDetail>('get_day_detail', { day }),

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
