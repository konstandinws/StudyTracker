// État de l'interface. La vérité est dans Rust : ici on garde le dernier
// état reçu et une horloge locale qui fait avancer l'affichage.
import { api } from './api';
import { loadOpenProjects, saveOpenProjects } from './folders';
import { dayKey } from './format';
import { loadPeriod, periodBounds, savePeriod, type HistoryPeriod } from './period';
import type { DayTotal, ProjectView, Snapshot, TaskView, ThemeMode } from './types';

const TICK_MS = 250;

function message(error: unknown): string {
  return typeof error === 'string' ? error : error instanceof Error ? error.message : String(error);
}

class Tracker {
  snap = $state<Snapshot | null>(null);
  now = $state(Date.now());
  mini = $state(false);
  error = $state<string | null>(null);

  /** Onglet affiché dans la grande fenêtre. */
  view = $state<'timer' | 'projects' | 'history'>('timer');
  /** Fenêtre de projet ouverte : 'new' pour en créer un, ou l'id du projet affiché. */
  projectDialog = $state<'new' | number | null>(null);
  /** Projets dont le dossier est ouvert dans la liste des tâches. */
  openProjects = $state<number[]>(loadOpenProjects());
  /** Période affichée dans l'historique (3, 6, 12 mois ou une année). */
  historyPeriod = $state<HistoryPeriod>(loadPeriod());
  /** Totaux des jours de la période (aujourd'hui tel qu'au dernier chargement). */
  history = $state<DayTotal[]>([]);
  /** Années qui contiennent de l'étude, de la plus récente à la plus ancienne. */
  historyYears = $state<number[]>([new Date().getFullYear()]);
  private historyRequest = 0;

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

  projects = $derived(this.snap?.projects ?? []);
  private projectsById = $derived(new Map(this.projects.map((p) => [p.id, p])));

  project(id: number | null): ProjectView | null {
    return id === null ? null : (this.projectsById.get(id) ?? null);
  }

  /** Temps total d'un projet, segment en cours compris. */
  projectMs(project: ProjectView): number {
    const s = this.snap;
    if (s?.running && s.runningSince !== null && this.currentTask?.projectId === project.id) {
      return project.closedMs + Math.max(0, this.now - s.runningSince);
    }
    return project.closedMs;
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

  /** Applique le nouvel état. Renvoie faux (et affiche l'erreur) si la commande a échoué. */
  private async apply(request: Promise<Snapshot>): Promise<boolean> {
    try {
      this.snap = await request;
      this.error = null;
      return true;
    } catch (error) {
      this.error = message(error);
      return false;
    }
  }

  loadHistory = async () => {
    const { from, to } = periodBounds(this.historyPeriod, dayKey(new Date()));
    // Si l'utilisateur change de période pendant le chargement, seule la dernière demande compte.
    const request = ++this.historyRequest;
    try {
      const [days, years] = await Promise.all([api.getHistory(from, to), api.getHistoryYears()]);
      if (request !== this.historyRequest) return;
      this.history = days;
      this.historyYears = years;
    } catch (error) {
      this.error = message(error);
    }
  };

  setHistoryPeriod = (period: HistoryPeriod) => {
    this.historyPeriod = period;
    savePeriod(period);
    this.loadHistory();
  };

  toggleMain = () => this.apply(this.running ? api.pauseMain() : api.startMain());
  startTask = (id: number) => this.apply(api.startTask(id));
  stopTask = () => this.apply(api.stopTask());
  addTask = (title: string, projectId?: number) => this.apply(api.addTask(title, projectId));
  renameTask = (id: number, title: string) => this.apply(api.renameTask(id, title));
  setDone = (id: number, done: boolean) => this.apply(api.setTaskDone(id, done));
  deleteTask = (id: number) => this.apply(api.deleteTask(id));

  /** Met ces tâches en tête, dans cet ordre (affichage immédiat, avant la réponse de Rust). */
  private showTaskOrder(ids: number[], change: (task: TaskView) => TaskView = (task) => task) {
    if (!this.snap) return;
    const byId = new Map(this.snap.tasks.map((task) => [task.id, task]));
    const moved = ids.map((id) => byId.get(id)).filter((task) => task !== undefined).map(change);
    const others = this.snap.tasks.filter((task) => !ids.includes(task.id));
    this.snap = { ...this.snap, tasks: [...moved, ...others] };
  }

  /** Nouvel ordre des tâches. Appliqué tout de suite à l'écran, puis enregistré. */
  reorderTasks = (ids: number[]) => {
    this.showTaskOrder(ids);
    return this.apply(api.reorderTasks(ids));
  };

  /** Range une tâche dans un projet (null = hors projet) ; `order` = nouvel ordre de ce groupe. */
  moveTask = (id: number, projectId: number | null, order: number[]) => {
    this.showTaskOrder(order, (task) => (task.id === id ? { ...task, projectId } : task));
    return this.apply(api.moveTask(id, projectId, order));
  };

  /** Nouvel ordre des projets. Appliqué tout de suite à l'écran, puis enregistré. */
  reorderProjects = (ids: number[]) => {
    if (this.snap) {
      const byId = new Map(this.snap.projects.map((project) => [project.id, project]));
      const moved = ids.map((id) => byId.get(id)).filter((project) => project !== undefined);
      const others = this.snap.projects.filter((project) => !ids.includes(project.id));
      this.snap = { ...this.snap, projects: [...moved, ...others] };
    }
    return this.apply(api.reorderProjects(ids));
  };

  isProjectOpen = (id: number) => this.openProjects.includes(id);
  toggleProject = (id: number) => this.setProjectOpen(id, !this.isProjectOpen(id));
  setProjectOpen = (id: number, open: boolean) => {
    const others = this.openProjects.filter((other) => other !== id);
    this.openProjects = open ? [...others, id] : others;
    saveOpenProjects(this.openProjects);
  };

  openNewProject = () => (this.projectDialog = 'new');
  openProject = (id: number) => (this.projectDialog = id);
  closeProjectDialog = () => (this.projectDialog = null);

  /** Crée un projet ; son dossier s'ouvre dans la liste des tâches. */
  createProject = async (name: string, description: string, tasks: string[]) => {
    const before = new Set(this.projects.map((project) => project.id));
    const ok = await this.apply(api.createProject(name, description, tasks));
    const created = this.projects.find((project) => !before.has(project.id));
    if (ok && created) this.setProjectOpen(created.id, true);
    return ok;
  };
  updateProject = (id: number, name: string, description: string) =>
    this.apply(api.updateProject(id, name, description));
  deleteProject = async (id: number) => {
    const ok = await this.apply(api.deleteProject(id));
    if (ok) this.setProjectOpen(id, false);
    return ok;
  };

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
    if (on) this.projectDialog = null;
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
