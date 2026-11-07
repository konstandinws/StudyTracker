<script lang="ts">
  import { tick } from 'svelte';
  import { flip } from 'svelte/animate';
  import { slide } from 'svelte/transition';
  import { tracker } from '../lib/tracker.svelte';
  import { formatClock, formatDay } from '../lib/format';
  import type { ProjectView, TaskView } from '../lib/types';
  import Icon from './Icon.svelte';
  import ProjectRow from './ProjectRow.svelte';
  import TaskRow from './TaskRow.svelte';

  let newTitle = $state('');

  // ---------- Liste : les dossiers de projet, puis les tâches sans projet ----------

  /** Groupe d'une tâche : l'id de son projet, ou null pour les tâches sans projet. */
  type Group = number | null;

  const tasks = $derived(tracker.snap?.tasks ?? []);
  const projects = $derived(tracker.projects);
  const knownProjects = $derived(new Set(projects.map((project) => project.id)));

  function groupOf(task: TaskView): Group {
    return task.projectId !== null && knownProjects.has(task.projectId) ? task.projectId : null;
  }

  /** Tâches terminées / total, par projet. */
  const counts = $derived.by(() => {
    const map = new Map<number, { done: number; total: number }>();
    for (const task of tasks) {
      const group = groupOf(task);
      if (group === null) continue;
      const count = map.get(group) ?? { done: 0, total: 0 };
      count.total += 1;
      if (task.done) count.done += 1;
      map.set(group, count);
    }
    return map;
  });

  // ---------- Glisser-déposer ----------
  // L'élément saisi suit la souris ; dès qu'il passe la moitié d'un voisin,
  // l'ordre change et les autres glissent à leur nouvelle place.
  // - Une tâche peut changer de groupe : lâchée sur un dossier, elle va à la fin
  //   du projet ; dans un dossier ouvert ou sous les dossiers, elle prend la place montrée.
  // - Un projet se déplace parmi les projets (son dossier se replie pendant le glisser).
  // Les tâches terminées restent en bas de leur groupe et ne se déplacent pas.

  const EDGE_PX = 28; // près du bord de la liste : défilement automatique
  const SCROLL_STEP_PX = 8;

  let listEl = $state<HTMLElement>();
  let dragOffset = $state(0); // décalage vertical de l'élément saisi
  let grabDelta = 0; // où l'élément a été saisi, depuis son bord haut

  // Tâche glissée
  let dragTaskId = $state<number | null>(null);
  let dragGroup = $state<Group>(null); // groupe où elle est montrée pendant le glisser
  let dragOrder = $state<number[]>([]); // ordre provisoire de ce groupe (elle comprise)
  let dropFolder = $state<number | null>(null); // dossier survolé : elle ira à la fin du projet
  let sourceGroup: Group = null;
  let startOrder: number[] = [];

  // Projet glissé
  let dragProjectId = $state<number | null>(null);
  let projectOrder = $state<number[] | null>(null);
  let startProjectOrder: number[] = [];

  /** Tâches non terminées d'un groupe, tâche glissée exclue, dans l'ordre enregistré. */
  function activeIds(group: Group): number[] {
    return tasks
      .filter((task) => !task.done && task.id !== dragTaskId && groupOf(task) === group)
      .map((task) => task.id);
  }

  const shownProjects = $derived.by((): ProjectView[] => {
    if (!projectOrder) return projects;
    const byId = new Map(projects.map((project) => [project.id, project]));
    return projectOrder.map((id) => byId.get(id)).filter((project) => project !== undefined);
  });

  /** Tâches affichées dans chaque groupe, la tâche glissée à sa place provisoire. */
  const shownGroups = $derived.by(() => {
    const groups = new Map<Group, TaskView[]>();
    const dragged = tasks.find((task) => task.id === dragTaskId);
    for (const task of tasks) {
      if (task === dragged) continue;
      const group = groupOf(task);
      groups.set(group, [...(groups.get(group) ?? []), task]);
    }
    if (dragged) {
      const list = groups.get(dragGroup) ?? [];
      const byId = new Map([...list, dragged].map((task) => [task.id, task]));
      const active = dragOrder.map((id) => byId.get(id)).filter((task) => task !== undefined);
      groups.set(dragGroup, [...active, ...list.filter((task) => !dragOrder.includes(task.id))]);
    }
    return groups;
  });

  const shown = (group: Group) => shownGroups.get(group) ?? [];
  const isOpen = (id: number) => tracker.isProjectOpen(id) && dragProjectId !== id;

  function taskEl(id: number) {
    return listEl?.querySelector<HTMLElement>(`[data-task="${id}"]`) ?? null;
  }

  function folderEl(id: number) {
    return listEl?.querySelector<HTMLElement>(`[data-folder="${id}"]`) ?? null;
  }

  /** Haut d'un élément dans le contenu de la liste.
   *  offsetTop ignore les animations en cours, ce qui évite les sauts. */
  function topOf(el: HTMLElement): number {
    let top = 0;
    for (let node: HTMLElement | null = el; node && node !== listEl; ) {
      top += node.offsetTop;
      node = node.offsetParent as HTMLElement | null;
    }
    return top;
  }

  const middleOf = (el: HTMLElement) => topOf(el) + el.offsetHeight / 2;

  /** Position du pointeur dans le contenu de la liste (défilement compris). */
  function pointerY(event: PointerEvent): number {
    if (!listEl) return 0;
    return event.clientY - listEl.getBoundingClientRect().top + listEl.scrollTop;
  }

  function autoScroll(event: PointerEvent) {
    if (!listEl) return;
    const box = listEl.getBoundingClientRect();
    if (event.clientY < box.top + EDGE_PX) listEl.scrollTop -= SCROLL_STEP_PX;
    else if (event.clientY > box.bottom - EDGE_PX) listEl.scrollTop += SCROLL_STEP_PX;
  }

  type Handler = (event: PointerEvent) => void;

  function listen(onMove: Handler, onEnd: () => void) {
    document.body.classList.add('dragging');
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onEnd);
    window.addEventListener('pointercancel', onEnd);
  }

  function unlisten(onMove: Handler, onEnd: () => void) {
    window.removeEventListener('pointermove', onMove);
    window.removeEventListener('pointerup', onEnd);
    window.removeEventListener('pointercancel', onEnd);
    document.body.classList.remove('dragging');
  }

  // ----- Tâches -----

  function grabTask(task: TaskView, event: PointerEvent) {
    if (event.button !== 0 || !listEl) return;
    const item = taskEl(task.id);
    if (!item) return;
    event.preventDefault();
    sourceGroup = groupOf(task);
    startOrder = activeIds(sourceGroup);
    dragTaskId = task.id;
    dragGroup = sourceGroup;
    dragOrder = [...startOrder];
    dropFolder = null;
    dragOffset = 0;
    grabDelta = pointerY(event) - topOf(item);
    listen(onTaskMove, onTaskEnd);
  }

  /** Où irait la tâche glissée, d'après la hauteur de son milieu :
   *  sur l'en-tête d'un dossier, dans un groupe, ou nulle part (entre deux dossiers). */
  function taskTarget(middle: number): { folder: number } | { group: Group } | null {
    let lastBottom = -Infinity;
    for (const project of shownProjects) {
      const folder = folderEl(project.id);
      const head = folder?.querySelector<HTMLElement>('[data-head]');
      if (!folder || !head) continue;
      const headTop = topOf(head);
      const headBottom = headTop + head.offsetHeight;
      if (middle >= headTop && middle <= headBottom) {
        // Sur l'en-tête de son propre dossier : simplement en tête du dossier.
        return project.id === dragGroup ? { group: project.id } : { folder: project.id };
      }
      const children = folder.querySelector<HTMLElement>('[data-children]');
      if (children && middle > headBottom && middle <= topOf(children) + children.offsetHeight) {
        return { group: project.id };
      }
      lastBottom = topOf(folder) + folder.offsetHeight;
    }
    return middle > lastBottom ? { group: null } : null;
  }

  async function onTaskMove(event: PointerEvent) {
    if (dragTaskId === null || !listEl) return;
    const item = taskEl(dragTaskId);
    if (!item) return;
    autoScroll(event);

    const top = pointerY(event) - grabDelta;
    const middle = top + item.offsetHeight / 2;
    const target = taskTarget(middle);
    dropFolder = target && 'folder' in target ? target.folder : null;

    if (target && 'group' in target) {
      // Nouvelle place : nombre de voisines du groupe dont le milieu est au-dessus.
      const others =
        target.group === dragGroup
          ? dragOrder.filter((id) => id !== dragTaskId)
          : activeIds(target.group);
      const index = others.filter((id) => {
        const other = taskEl(id);
        return other !== null && middleOf(other) < middle;
      }).length;
      if (target.group !== dragGroup || index !== dragOrder.indexOf(dragTaskId)) {
        others.splice(index, 0, dragTaskId);
        dragGroup = target.group;
        dragOrder = others;
        await tick();
      }
    }

    if (dragTaskId === null) return; // lâchée pendant l'attente
    const current = taskEl(dragTaskId); // nouvel élément si elle a changé de groupe
    if (current) dragOffset = top - topOf(current);
  }

  function onTaskEnd() {
    unlisten(onTaskMove, onTaskEnd);
    const id = dragTaskId;
    const folder = dropFolder;
    const group = dragGroup;
    const order = dragOrder;
    dragTaskId = null;
    dropFolder = null;
    dragOrder = [];
    dragOffset = 0;
    if (id === null) return;

    if (folder !== null) {
      tracker.moveTask(id, folder, [...activeIds(folder).filter((other) => other !== id), id]);
    } else if (group !== sourceGroup) {
      tracker.moveTask(id, group, order);
    } else if (order.join(',') !== startOrder.join(',')) {
      tracker.reorderTasks(order);
    }
  }

  /** Flèches ↑/↓ sur la poignée : monte ou descend la tâche d'un cran dans son groupe. */
  function moveTaskBy(task: TaskView, direction: -1 | 1) {
    const ids = activeIds(groupOf(task));
    const from = ids.indexOf(task.id);
    const to = from + direction;
    if (from < 0 || to < 0 || to >= ids.length) return;
    [ids[from], ids[to]] = [ids[to], ids[from]];
    tracker.reorderTasks(ids);
  }

  // ----- Projets -----

  function grabProject(project: ProjectView, event: PointerEvent) {
    if (event.button !== 0 || !listEl) return;
    const folder = folderEl(project.id);
    if (!folder) return;
    event.preventDefault();
    startProjectOrder = projects.map((p) => p.id);
    projectOrder = [...startProjectOrder];
    dragProjectId = project.id;
    dragOffset = 0;
    grabDelta = pointerY(event) - topOf(folder);
    listen(onProjectMove, onProjectEnd);
  }

  async function onProjectMove(event: PointerEvent) {
    if (dragProjectId === null || !projectOrder || !listEl) return;
    const folder = folderEl(dragProjectId);
    if (!folder) return;
    autoScroll(event);

    const top = pointerY(event) - grabDelta;
    const middle = top + folder.offsetHeight / 2;
    const others = projectOrder.filter((id) => id !== dragProjectId);
    const index = others.filter((id) => {
      const other = folderEl(id);
      return other !== null && middleOf(other) < middle;
    }).length;
    if (index !== projectOrder.indexOf(dragProjectId)) {
      others.splice(index, 0, dragProjectId);
      projectOrder = others;
      await tick();
    }

    if (dragProjectId === null) return;
    const current = folderEl(dragProjectId);
    if (current) dragOffset = top - topOf(current);
  }

  function onProjectEnd() {
    unlisten(onProjectMove, onProjectEnd);
    const order = projectOrder;
    dragProjectId = null;
    projectOrder = null;
    dragOffset = 0;
    if (order && order.join(',') !== startProjectOrder.join(',')) tracker.reorderProjects(order);
  }

  /** Flèches ↑/↓ sur la poignée d'un dossier : monte ou descend le projet d'un cran. */
  function moveProjectBy(id: number, direction: -1 | 1) {
    const ids = projects.map((project) => project.id);
    const from = ids.indexOf(id);
    const to = from + direction;
    if (from < 0 || to < 0 || to >= ids.length) return;
    [ids[from], ids[to]] = [ids[to], ids[from]];
    tracker.reorderProjects(ids);
  }

  const current = $derived(tracker.currentTask);
  const hasTime = $derived(tracker.mainMs > 0);
  const mainLabel = $derived(tracker.running ? 'Pause' : hasTime ? 'Reprendre' : 'Démarrer');
  const status = $derived(tracker.running ? 'En cours' : hasTime ? 'En pause' : 'Prêt');

  async function addTask(event: SubmitEvent) {
    event.preventDefault();
    const title = newTitle.trim();
    if (!title) return;
    await tracker.addTask(title);
    newTitle = '';
  }
</script>

<div class="timer">
  <section class="clock-block" aria-label="Chrono principal">
    <span class="label">{formatDay(tracker.now)}</span>
    <div class="clock-line">
      <div class="clock" class:paused={!tracker.running}>{formatClock(tracker.mainMs)}</div>
      <div class="play-slot">
        <button class="play" onclick={tracker.toggleMain} title={mainLabel} aria-label={mainLabel}>
          <Icon name={tracker.running ? 'pause' : 'play'} size={26} />
        </button>
      </div>
    </div>
    <span class="status" class:live={tracker.running}>{status}</span>
  </section>

  <section class="current" class:live={tracker.running && !!current} aria-label="Tâche en cours">
    <h2 class="label">Tâche en cours</h2>
    {#if current}
      <div class="current-row">
        <span class="current-title">{current.title}</span>
        <span class="current-time">{formatClock(tracker.taskMs(current))}</span>
      </div>
    {:else}
      <p class="empty">Aucune tâche lancée. Clique sur ▶ à côté d'une tâche pour la démarrer.</p>
    {/if}
  </section>

  <section class="tasks" aria-label="Tâches">
    <h2 class="label">Tâches</h2>
    {#snippet taskItems(group: Group)}
      {#each shown(group) as task (task.id)}
        <li
          class="item"
          class:dragged={dragTaskId === task.id}
          data-task={task.id}
          style:transform={dragTaskId === task.id ? `translateY(${dragOffset}px)` : null}
          animate:flip={{ duration: dragTaskId === task.id ? 0 : 160 }}
        >
          <TaskRow
            {task}
            ongrab={(event) => grabTask(task, event)}
            onmove={(direction) => moveTaskBy(task, direction)}
          />
        </li>
      {/each}
    {/snippet}

    {#if tasks.length > 0 || projects.length > 0}
      <ul class="list" bind:this={listEl}>
        {#each shownProjects as project (project.id)}
          <li
            class="folder"
            class:dragged={dragProjectId === project.id}
            data-folder={project.id}
            style:transform={dragProjectId === project.id ? `translateY(${dragOffset}px)` : null}
            animate:flip={{ duration: dragProjectId === project.id ? 0 : 160 }}
          >
            <div data-head>
              <ProjectRow
                {project}
                open={isOpen(project.id)}
                done={counts.get(project.id)?.done ?? 0}
                total={counts.get(project.id)?.total ?? 0}
                dropTarget={dropFolder === project.id}
                ongrab={(event) => grabProject(project, event)}
                onmove={(direction) => moveProjectBy(project.id, direction)}
              />
            </div>
            {#if isOpen(project.id)}
              <ul class="children" data-children transition:slide={{ duration: 150 }}>
                {@render taskItems(project.id)}
                {#if shown(project.id).length === 0}
                  <li class="none">Aucune tâche. Glisse une tâche ici, ou ouvre le projet (⋯).</li>
                {/if}
              </ul>
            {/if}
          </li>
        {/each}
        {@render taskItems(null)}
      </ul>
    {:else}
      <p class="empty">Ajoute ta première tâche ci-dessous.</p>
    {/if}
    <div class="add-row">
      <form class="add" onsubmit={addTask}>
        <input
          id="new-task"
          bind:value={newTitle}
          placeholder="+ Ajouter une tâche, puis Entrée"
          maxlength="200"
          autocomplete="off"
          aria-label="Nouvelle tâche"
        />
      </form>
      <button
        class="new-project"
        onclick={tracker.openNewProject}
        title="Nouveau projet"
        aria-label="Créer un projet"
      >
        <Icon name="folder-plus" size={18} />
      </button>
    </div>
  </section>
</div>

<style>
  .timer {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .label {
    margin: 0;
    font: 500 11px/1.2 var(--font-digits);
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--muted);
  }

  .clock-block {
    display: grid;
    gap: 8px;
  }

  .clock-line {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  /* Tout l'espace à droite du chrono ; le bouton y est centré. */
  .play-slot {
    flex: 1;
    display: flex;
    justify-content: center;
  }

  .clock {
    /* rétrécit un peu quand la fenêtre est étroite, pour laisser la place au bouton */
    font: 700 clamp(40px, 13vw, 58px) / 1 var(--font-digits);
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
  }

  .clock.paused {
    color: var(--muted);
  }

  .play {
    width: 56px;
    height: 56px;
    flex: none;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: var(--accent-ink);
  }

  .play:hover {
    opacity: 0.85;
  }

  .status {
    font-size: 12.5px;
    color: var(--muted);
  }

  .status.live {
    color: var(--text);
  }

  .current {
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 12px 14px;
    display: grid;
    gap: 10px;
  }

  .current.live {
    border-color: var(--live);
  }

  .current-row {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .current-title {
    flex: 1;
    min-width: 0;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .current-time {
    font: 600 15px var(--font-digits);
    font-variant-numeric: tabular-nums;
    color: var(--muted);
  }

  .current.live .current-time {
    color: var(--live);
  }

  .empty {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }

  .tasks {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .list {
    /* position: relative → positions mesurées depuis la liste */
    position: relative;
    list-style: none;
    margin: 0;
    padding: 0 2px 0 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
    min-height: 0;
  }

  /* Tâches d'un projet : en retrait, sous le dossier */
  .children {
    list-style: none;
    margin: 6px 0 0 14px;
    padding: 0 0 0 10px;
    border-left: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .none {
    padding: 4px 2px;
    font-size: 12.5px;
    color: var(--muted);
  }

  .item,
  .folder {
    /* au lâcher, l'élément glisse jusqu'à sa place */
    transition: transform 0.15s ease;
  }

  .item.dragged,
  .folder.dragged {
    position: relative;
    z-index: 2;
    transition: none;
    filter: drop-shadow(0 8px 16px var(--shadow));
  }

  /* pendant un glisser : curseur « main fermée » partout, pas de sélection de texte */
  :global(body.dragging),
  :global(body.dragging *) {
    cursor: grabbing !important;
  }

  .add-row {
    display: flex;
    gap: 8px;
  }

  .add {
    flex: 1;
    min-width: 0;
  }

  .new-project {
    width: 40px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 10px;
    border: 1px dashed var(--line);
    background: var(--surface);
    color: var(--muted);
  }

  .new-project:hover {
    border-style: solid;
    color: var(--text);
  }

  .add input {
    width: 100%;
    background: var(--surface);
    border: 1px dashed var(--line);
    border-radius: 10px;
    padding: 9px 12px;
  }

  .add input::placeholder {
    color: var(--muted);
  }

  .add input:focus {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
    border-style: solid;
  }
</style>
