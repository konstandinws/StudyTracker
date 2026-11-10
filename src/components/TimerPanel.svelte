<script lang="ts">
  import { onDestroy } from 'svelte';
  import { slide } from 'svelte/transition';
  import { move } from '../lib/animate';
  import { ListDrag, shifted } from '../lib/drag.svelte';
  import { tracker } from '../lib/tracker.svelte';
  import { formatClock, formatDay } from '../lib/format';
  import type { Item, TaskView } from '../lib/types';
  import Icon from './Icon.svelte';
  import ProjectRow from './ProjectRow.svelte';
  import TaskRow from './TaskRow.svelte';

  let newTitle = $state('');

  // ---------- Liste principale : dossiers de projet et tâches sans projet, mêlés ----------
  // Chaque élément a une clé : « t12 » pour la tâche 12, « p3 » pour le projet 3.

  type Key = string;
  /** Groupe : l'id d'un projet (ses tâches), ou null pour la liste principale. */
  type Group = number | null;

  const keyOf = (item: Item): Key => (item.kind === 'task' ? 't' : 'p') + item.id;
  const isProjectKey = (key: Key) => key[0] === 'p';
  const idOf = (key: Key) => Number(key.slice(1));
  const itemOf = (key: Key): Item => ({
    kind: isProjectKey(key) ? 'project' : 'task',
    id: idOf(key),
  });

  const tasks = $derived(tracker.snap?.tasks ?? []);
  const root = $derived(tracker.snap?.root ?? []);
  const taskById = $derived(new Map(tasks.map((task) => [task.id, task])));

  /** Tâches terminées / total, par projet. */
  const counts = $derived.by(() => {
    const map = new Map<number, { done: number; total: number }>();
    for (const task of tasks) {
      if (task.projectId === null) continue;
      const count = map.get(task.projectId) ?? { done: 0, total: 0 };
      count.total += 1;
      if (task.done) count.done += 1;
      map.set(task.projectId, count);
    }
    return map;
  });

  // ---------- Glisser-déposer (mécanique commune : lib/drag.svelte.ts) ----------
  // L'élément saisi suit la souris ; dès qu'il passe la moitié d'un voisin,
  // l'ordre change et les autres glissent à leur nouvelle place.
  // - Un dossier se range n'importe où dans la liste principale (il se replie pendant le glisser).
  // - Une tâche peut changer de groupe : lâchée sur un dossier, elle va à la fin du projet ;
  //   dans un dossier ouvert ou dans la liste principale, elle prend la place montrée.
  // Les tâches terminées restent en bas de leur groupe et ne se déplacent pas.

  let dragGroup = $state<Group>(null); // groupe où l'élément glissé est montré
  let dragOrder = $state<Key[]>([]); // ordre provisoire de ce groupe (lui compris)
  let dropFolder = $state<number | null>(null); // dossier survolé : la tâche ira à la fin du projet
  let sourceGroup: Group = null;
  let startOrder: Key[] = [];

  const drag: ListDrag<Key> = new ListDrag<Key>({
    start(key) {
      sourceGroup = groupOfKey(key);
      startOrder = activeKeys(sourceGroup);
      dragGroup = sourceGroup;
      dragOrder = [...startOrder];
      dropFolder = null;
    },
    move(key, middle) {
      // Un dossier reste dans la liste principale ; une tâche peut changer de groupe.
      const target: { folder: number } | { group: Group } = isProjectKey(key)
        ? { group: null }
        : taskTarget(middle);
      dropFolder = 'folder' in target ? target.folder : null;
      if (!('group' in target)) return false;

      // Nouvelle place parmi les voisins du groupe visé.
      const others =
        target.group === dragGroup
          ? dragOrder.filter((other) => other !== key)
          : activeKeys(target.group);
      const index = drag.indexAt(others, middle);
      if (target.group === dragGroup && index === dragOrder.indexOf(key)) return false;
      others.splice(index, 0, key);
      dragGroup = target.group;
      dragOrder = others;
      return true;
    },
    drop(key) {
      const folder = dropFolder;
      const group = dragGroup;
      const order = dragOrder;
      dropFolder = null;
      dragOrder = [];
      if (!isProjectKey(key) && folder !== null) {
        // Lâchée sur un dossier : à la fin du projet.
        const end = [...activeKeys(folder).filter((other) => other !== key), key];
        tracker.moveTask(idOf(key), folder, end.map(itemOf));
      } else if (!isProjectKey(key) && group !== sourceGroup) {
        tracker.moveTask(idOf(key), group, order.map(itemOf));
      } else if (order.join(',') !== startOrder.join(',')) {
        tracker.reorder(group, order.map(itemOf));
      }
    },
  });
  onDestroy(drag.cancel);

  /** Groupe d'un élément : le projet d'une tâche, ou la liste principale. */
  function groupOfKey(key: Key): Group {
    return isProjectKey(key) ? null : (taskById.get(idOf(key))?.projectId ?? null);
  }

  /** Éléments déplaçables d'un groupe (tout sauf les tâches terminées), élément glissé
   *  exclu, dans l'ordre enregistré. */
  function activeKeys(group: Group): Key[] {
    const keys =
      group === null
        ? root.filter((item) => item.kind === 'project' || !taskById.get(item.id)?.done).map(keyOf)
        : tasks.filter((task) => task.projectId === group && !task.done).map((task) => 't' + task.id);
    return keys.filter((key) => key !== drag.key);
  }

  /** Liste principale affichée, l'élément glissé à sa place provisoire. */
  const shownRoot = $derived.by((): Key[] => {
    const base = root.map(keyOf).filter((key) => key !== drag.key);
    if (drag.key === null || dragGroup !== null) return base;
    return [...dragOrder, ...base.filter((key) => !dragOrder.includes(key))];
  });

  /** Tâches affichées dans un dossier, la tâche glissée à sa place provisoire. */
  function shownTasks(projectId: number): TaskView[] {
    const own = tasks.filter((task) => task.projectId === projectId && 't' + task.id !== drag.key);
    const dragged = drag.key && !isProjectKey(drag.key) ? taskById.get(idOf(drag.key)) : undefined;
    if (!dragged || dragGroup !== projectId) return own;
    const byKey = new Map([...own, dragged].map((task) => ['t' + task.id, task]));
    const active = dragOrder.map((key) => byKey.get(key)).filter((task) => task !== undefined);
    return [...active, ...own.filter((task) => !dragOrder.includes('t' + task.id))];
  }

  const isOpen = (id: number) => tracker.isProjectOpen(id) && drag.key !== 'p' + id;

  /** Où irait la tâche glissée, d'après la hauteur de son milieu : sur l'en-tête d'un
   *  dossier (elle ira à la fin du projet), dans un dossier ouvert, ou dans la liste principale. */
  function taskTarget(middle: number): { folder: number } | { group: Group } {
    for (const key of shownRoot) {
      if (!isProjectKey(key)) continue;
      const folder = drag.el(key);
      const head = folder?.querySelector<HTMLElement>(':scope > [data-head]');
      if (!folder || !head) continue;
      const id = idOf(key);
      const headTop = drag.topOf(head);
      const headBottom = headTop + head.offsetHeight;
      if (middle >= headTop && middle <= headBottom) {
        // Sur l'en-tête de son propre dossier : simplement en tête du dossier.
        return id === dragGroup ? { group: id } : { folder: id };
      }
      const children = folder.querySelector<HTMLElement>(':scope > [data-children]');
      if (children && middle > headBottom && middle <= drag.topOf(children) + children.offsetHeight) {
        return { group: id };
      }
    }
    return { group: null };
  }

  /** Flèches ↑/↓ sur une poignée : monte ou descend l'élément d'un cran dans son groupe. */
  function moveBy(key: Key, direction: -1 | 1) {
    const group = groupOfKey(key);
    const keys = shifted(activeKeys(group), key, direction);
    if (keys) tracker.reorder(group, keys.map(itemOf));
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
    {#snippet taskRow(task: TaskView)}
      <TaskRow
        {task}
        ongrab={(event) => drag.grab('t' + task.id, event)}
        onmove={(direction) => moveBy('t' + task.id, direction)}
      />
    {/snippet}

    {#if root.length > 0}
      <ul class="list" bind:this={drag.list}>
        {#each shownRoot as key (key)}
          <li
            class:folder={isProjectKey(key)}
            class:item={!isProjectKey(key)}
            class:dragged={drag.key === key}
            data-key={key}
            style:transform={drag.key === key ? `translateY(${drag.offset}px)` : null}
            animate:move={{ duration: drag.key === key ? 0 : 160 }}
          >
            {#if isProjectKey(key)}
              {@const project = tracker.project(idOf(key))}
              {#if project}
                <div data-head>
                  <ProjectRow
                    {project}
                    open={isOpen(project.id)}
                    done={counts.get(project.id)?.done ?? 0}
                    total={counts.get(project.id)?.total ?? 0}
                    dropTarget={dropFolder === project.id}
                    ongrab={(event) => drag.grab(key, event)}
                    onmove={(direction) => moveBy(key, direction)}
                  />
                </div>
                {#if isOpen(project.id)}
                  <ul class="children" data-children transition:slide={{ duration: 150 }}>
                    {#each shownTasks(project.id) as task (task.id)}
                      <li
                        class="item"
                        class:dragged={drag.key === 't' + task.id}
                        data-key={'t' + task.id}
                        style:transform={drag.key === 't' + task.id
                          ? `translateY(${drag.offset}px)`
                          : null}
                        animate:move={{ duration: drag.key === 't' + task.id ? 0 : 160 }}
                      >
                        {@render taskRow(task)}
                      </li>
                    {/each}
                    {#if shownTasks(project.id).length === 0}
                      <li class="none">Aucune tâche. Glisse une tâche ici, ou ouvre le projet (⋯).</li>
                    {/if}
                  </ul>
                {/if}
              {/if}
            {:else}
              {@const task = taskById.get(idOf(key))}
              {#if task}
                {@render taskRow(task)}
              {/if}
            {/if}
          </li>
        {/each}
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
    overflow-x: hidden; /* jamais de défilement horizontal */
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
