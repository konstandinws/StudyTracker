// État de l'interface. La vérité est dans Rust : ici on garde le dernier
// état reçu et une horloge locale qui fait avancer l'affichage.
import { api } from './api';
import type { DayTotal, Snapshot, TaskView, ThemeMode } from './types';

const TICK_MS = 250;
/** 53 semaines, comme GitHub. */
export const HISTORY_DAYS = 53 * 7;

function message(error: unknown): string {
  return typeof error === 'string' ? error : error instanceof Error ? error.message : String(error);
}

class Tracker {
  snap = $state<Snapshot | null>(null);
  now = $state(Date.now());
  mini = $state(false);
  error = $state<string | null>(null);

  /** Onglet affiché dans la grande fenêtre. */
  view = $state<'timer' | 'history'>('timer');
  /** Totaux des jours passés (et d'aujourd'hui au moment du chargement). */
  history = $state<DayTotal[]>([]);

  /** Thème choisi ("system" tant que l'utilisateur n'a rien choisi). */
  theme = $state<ThemeMode>('system');
  /** Vrai une fois le thème enregistré chargé (évite un flash au démarrage). */
  settingsLoaded = $state(false);
  private systemDark = $state(matchMedia('(prefers-color-scheme: dark)').matches);

  /** Thème réellement affiché. */
  effectiveTheme = $derived<'light' | 'dark'>(
    this.theme === 'system' ? (this.systemDark ? 'dark' : 'light') : this.theme,
  );

  /** Temps d'étude du jour, segment en cours compris. */
  mainMs = $derived.by(() => {
    const s = this.snap;
    if (!s) return 0;
    const open =
      s.running && s.runningSince !== null
        ? Math.max(0, this.now - Math.max(s.runningSince, s.dayStart))
        : 0;
    return s.todayClosedMs + open;
  });

  running = $derived(this.snap?.running ?? false);

  /** Tâche lancée, ou mise en pause avec le chrono. */
  currentTask = $derived(
    this.snap?.tasks.find((t) => t.id === this.snap?.currentTaskId) ?? null,
  );

  /** Temps total d'une tâche, segment en cours compris. */
  taskMs(task: TaskView): number {
    const s = this.snap;
    if (s?.running && s.runningSince !== null && s.currentTaskId === task.id) {
      return task.closedMs + Math.max(0, this.now - s.runningSince);
    }
    return task.closedMs;
  }

  private started = false;
  private refreshing = false;

  async init() {
    if (this.started) return;
    this.started = true;
    await api.onStateChanged((snapshot) => (this.snap = snapshot));
    await api.onSettingsChanged((settings) => (this.theme = settings.theme));
    await api.onHistoryChanged(() => this.loadHistory());
    matchMedia('(prefers-color-scheme: dark)').addEventListener(
      'change',
      (event) => (this.systemDark = event.matches),
    );
    try {
      this.theme = (await api.getSettings()).theme;
    } catch (error) {
      this.error = message(error);
    }
    this.settingsLoaded = true;
    await this.apply(api.getState());
    try {
      this.mini = await api.getMiniMode();
    } catch {
      this.mini = false;
    }
    setInterval(() => this.tick(), TICK_MS);
  }

  private tick() {
    this.now = Date.now();
    // Minuit passé : on redemande l'état pour repartir de zéro sur le nouveau jour.
    if (this.snap && this.now >= this.snap.dayEnd && !this.refreshing) {
      this.refreshing = true;
      Promise.all([this.apply(api.getState()), this.loadHistory()]).finally(
        () => (this.refreshing = false),
      );
    }
  }

  private async apply(request: Promise<Snapshot>) {
    try {
      this.snap = await request;
      this.error = null;
    } catch (error) {
      this.error = message(error);
    }
  }

  loadHistory = async () => {
    try {
      this.history = await api.getHistory(HISTORY_DAYS);
    } catch (error) {
      this.error = message(error);
    }
  };

  toggleMain = () => this.apply(this.running ? api.pauseMain() : api.startMain());
  startTask = (id: number) => this.apply(api.startTask(id));
  stopTask = () => this.apply(api.stopTask());
  addTask = (title: string) => this.apply(api.addTask(title));
  renameTask = (id: number, title: string) => this.apply(api.renameTask(id, title));
  setDone = (id: number, done: boolean) => this.apply(api.setTaskDone(id, done));
  deleteTask = (id: number) => this.apply(api.deleteTask(id));

  /** Bascule clair ↔ sombre (à partir du thème affiché). */
  toggleTheme = async () => {
    const next: ThemeMode = this.effectiveTheme === 'dark' ? 'light' : 'dark';
    this.theme = next; // changement immédiat à l'écran
    try {
      this.theme = (await api.setTheme(next)).theme;
    } catch (error) {
      this.error = message(error);
    }
  };

  private switchingMini = false;

  setMini = async (on: boolean) => {
    if (this.switchingMini || this.mini === on) return;
    this.switchingMini = true;
    try {
      await api.setMiniMode(on);
      this.mini = on;
    } catch (error) {
      this.error = message(error);
    } finally {
      this.switchingMini = false;
    }
  };
}

export const tracker = new Tracker();
