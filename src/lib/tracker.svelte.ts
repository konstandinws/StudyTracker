// État de l'interface. La vérité est dans Rust : ici on garde le dernier
// état reçu et une horloge locale qui fait avancer l'affichage.
import { api } from './api';
import { loadOpenProjects, saveOpenProjects } from './folders';
import { dayKey } from './format';
import { loadPeriod, periodBounds, savePeriod, type HistoryPeriod } from './period';
import type { DayTotal, Item, ProjectView, Snapshot, TaskView, ThemeMode } from './types';

const TICK_MS = 250;
/** Entre deux tics, l'horloge a sauté plus que ça : le PC sort sans doute de veille. */
const WAKE_JUMP_MS = 5000;

function message(error: unknown): string {
  return typeof error === 'string' ? error : error instanceof Error ? error.message : String(error);
}

class Tracker {
  snap = $state<Snapshot | null>(null);
  now = $state(Date.now());
  mini = $state(false);
  error = $state<string | null>(null);

  /** Onglet affiché dans la grande fenêtre. */
  view = $state<'timer' | 'projects' | 'playlist' | 'history'>('timer');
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
    const previous = this.now;
    this.now = Date.now();
    // Minuit passé : on redemande l'état pour repartir de zéro sur le nouveau jour.
    const newDay = this.snap !== null && this.now >= this.snap.dayEnd;
    // Sortie de veille : Rust met le chrono en pause au dernier signe de vie dès qu'on
    // le lui demande. On redemande l'état pour ne pas afficher le temps de veille.
    // (Une fenêtre cachée ralentit aussi les tics : ça coûte juste un appel de plus.)
    const woke = this.now - previous > WAKE_JUMP_MS;
    if ((newDay || woke) && !this.refreshing) {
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

  /**
   * Affiche tout de suite un nouvel ordre, avant la réponse de Rust.
   * `group` : le projet dont on range les tâches, ou null pour la liste principale.
   * `moved` : une tâche qui vient d'entrer dans ce groupe.
   */
  private showOrder(group: number | null, items: Item[], moved?: number) {
    if (!this.snap) return;
    const same = (a: Item, b: Item) => a.kind === b.kind && a.id === b.id;

    // Tâches : celles rangées passent devant, dans l'ordre donné (l'ordre d'un projet en dépend).
    const ids = items.filter((item) => item.kind === 'task').map((item) => item.id);
    const tasks = this.snap.tasks.map((task) =>
      task.id === moved ? { ...task, projectId: group } : task,
    );
    const byId = new Map(tasks.map((task) => [task.id, task]));
    const ordered = ids.map((id) => byId.get(id)).filter((task) => task !== undefined);

    // Liste principale : la tâche qui entre dans un projet la quitte ; si on la range, nouvel ordre.
    let root = this.snap.root.filter((entry) => !(entry.kind === 'task' && entry.id === moved));
    if (group === null) root = [...items, ...root.filter((entry) => !items.some((i) => same(i, entry)))];

    // Projets : même ordre relatif que dans la liste principale (page Projets).
    const rank = new Map(root.filter((e) => e.kind === 'project').map((e, index) => [e.id, index]));
    const projects = [...this.snap.projects].sort(
      (a, b) => (rank.get(a.id) ?? 0) - (rank.get(b.id) ?? 0),
    );

    this.snap = {
      ...this.snap,
      tasks: [...ordered, ...tasks.filter((task) => !ids.includes(task.id))],
      root,
      projects,
    };
  }

  /** Nouvel ordre d'un groupe (tâches d'un projet, ou liste principale avec null). */
  reorder = (group: number | null, items: Item[]) => {
    this.showOrder(group, items);
    return this.apply(api.reorder(items));
  };

  /** Range une tâche dans un projet (null = liste principale) ; `order` = nouvel ordre de ce groupe. */
  moveTask = (id: number, projectId: number | null, order: Item[]) => {
    this.showOrder(projectId, order, id);
    return this.apply(api.moveTask(id, projectId, order));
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

  /** `music` : la playlist n'est pas vide (le mode mini montre aussi la musique). */
  setMini = async (on: boolean, music = false) => {
    if (this.switchingMini || this.mini === on) return;
    this.switchingMini = true;
    if (on) this.projectDialog = null;
    try {
      await api.setMiniMode(on, music);
      this.mini = on;
    } catch (error) {
      this.error = message(error);
    } finally {
      this.switchingMini = false;
    }
  };
}

export const tracker = new Tracker();
