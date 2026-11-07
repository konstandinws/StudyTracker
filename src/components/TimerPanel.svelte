<script lang="ts">
  import { tick } from 'svelte';
  import { slide } from 'svelte/transition';
  import { move } from '../lib/animate';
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

  // ---------- Glisser-déposer ----------
  // L'élément saisi suit la souris ; dès qu'il passe la moitié d'un voisin,
  // l'ordre change et les autres glissent à leur nouvelle place.
  // - Un dossier se range n'importe où dans la liste principale (il se replie pendant le glisser).
  // - Une tâche peut changer de groupe : lâchée sur un dossier, elle va à la fin du projet ;
  //   dans un dossier ouvert ou dans la liste principale, elle prend la place montrée.
  // Les tâches terminées restent en bas de leur groupe et ne se déplacent pas.

  const EDGE_PX = 32; // près du haut ou du bas de la liste : défilement automatique
  const SCROLL_PX_PER_MS = 0.5; // vitesse maximale du défilement automatique (500 px/s)

  let listEl = $state<HTMLElement>();
  let dragOffset = $state(0); // décalage vertical de l'élément saisi
  let grabDelta = 0; // où l'élément a été saisi, depuis son bord haut
  let pointer: PointerEvent | null = null; // dernière position du pointeur pendant le glisser
  let scrollFrame = 0;
  let lastFrame = 0;
  let scrollCarry = 0; // fraction de pixel pas encore défilée

  let dragKey = $state<Key | null>(null); // élément glissé
  let dragGroup = $state<Group>(null); // groupe où il est montré pendant le glisser
  let dragOrder = $state<Key[]>([]); // ordre provisoire de ce groupe (lui compris)
  let dropFolder = $state<number | null>(null); // dossier survolé : la tâche ira à la fin du projet
  let sourceGroup: Group = null;
  let startOrder: Key[] = [];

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
    return keys.filter((key) => key !== dragKey);
  }

  /** Liste principale affichée, l'élément glissé à sa place provisoire. */
  const shownRoot = $derived.by((): Key[] => {
    const base = root.map(keyOf).filter((key) => key !== dragKey);
    if (dragKey === null || dragGroup !== null) return base;
    return [...dragOrder, ...base.filter((key) => !dragOrder.includes(key))];
  });

  /** Tâches affichées dans un dossier, la tâche glissée à sa place provisoire. */
  function shownTasks(projectId: number): TaskView[] {
    const own = tasks.filter((task) => task.projectId === projectId && 't' + task.id !== dragKey);
    const dragged = dragKey && !isProjectKey(dragKey) ? taskById.get(idOf(dragKey)) : undefined;
    if (!dragged || dragGroup !== projectId) return own;
    const byKey = new Map([...own, dragged].map((task) => ['t' + task.id, task]));
    const active = dragOrder.map((key) => byKey.get(key)).filter((task) => task !== undefined);
    return [...active, ...own.filter((task) => !dragOrder.includes('t' + task.id))];
  }

  const isOpen = (id: number) => tracker.isProjectOpen(id) && dragKey !== 'p' + id;

  function elOf(key: Key) {
    return listEl?.querySelector<HTMLElement>(`[data-key="${key}"]`) ?? null;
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

  /** Bas du contenu de la liste, tel que posé (sans le décalage de l'élément glissé). */
  function contentBottom(): number {
    const last = listEl?.lastElementChild as HTMLElement | null;
    return last ? topOf(last) + last.offsetHeight : 0;
  }

  /** Décalage qui garde l'élément sous le pointeur, sans sortir du contenu de la liste :
   *  sinon l'élément agrandit la zone à faire défiler et la liste défile sans fin. */
  function offsetFor(el: HTMLElement, top: number): number {
    const shownTop = Math.max(0, Math.min(top, contentBottom() - el.offsetHeight));
    return shownTop - topOf(el);
  }

  /** Pendant un glisser, à chaque image : fait défiler la liste si le pointeur approche de son
   *  haut ou de son bas. La vitesse dépend du temps (pas du nombre de mouvements de souris)
   *  et augmente à l'approche du bord. */
  function scrollLoop(time: number) {
    scrollFrame = requestAnimationFrame(scrollLoop);
    const elapsed = lastFrame ? Math.min(time - lastFrame, 50) : 0;
    lastFrame = time;
    if (!listEl || !pointer) return;

    const box = listEl.getBoundingClientRect();
    const y = pointer.clientY;
    const depth =
      y < box.top + EDGE_PX
        ? y - (box.top + EDGE_PX)
        : y > box.bottom - EDGE_PX
          ? y - (box.bottom - EDGE_PX)
          : 0;
    if (depth === 0) {
      scrollCarry = 0;
      return;
    }
    const speed = Math.max(-1, Math.min(1, depth / EDGE_PX));
    scrollCarry += speed * SCROLL_PX_PER_MS * elapsed;
    const step = Math.trunc(scrollCarry);
    if (step === 0) return;
    scrollCarry -= step;
    const before = listEl.scrollTop;
    listEl.scrollTop += step;
    // Le contenu a bougé sous le pointeur : on replace l'élément glissé.
    if (listEl.scrollTop !== before) onDragMove(pointer);
  }

  function grab(key: Key, event: PointerEvent) {
    if (event.button !== 0 || !listEl) return;
    const el = elOf(key);
    if (!el) return;
    event.preventDefault();
    sourceGroup = groupOfKey(key);
    startOrder = activeKeys(sourceGroup);
    dragKey = key;
    dragGroup = sourceGroup;
    dragOrder = [...startOrder];
    dropFolder = null;
    dragOffset = 0;
    grabDelta = pointerY(event) - topOf(el);
    pointer = null;
    lastFrame = 0;
    scrollCarry = 0;
    scrollFrame = requestAnimationFrame(scrollLoop);
    document.body.classList.add('dragging');
    window.addEventListener('pointermove', onDragMove);
    window.addEventListener('pointerup', onDragEnd);
    window.addEventListener('pointercancel', onDragEnd);
  }

  /** Où irait la tâche glissée, d'après la hauteur de son milieu : sur l'en-tête d'un
   *  dossier (elle ira à la fin du projet), dans un dossier ouvert, ou dans la liste principale. */
  function taskTarget(middle: number): { folder: number } | { group: Group } {
    for (const key of shownRoot) {
      if (!isProjectKey(key)) continue;
      const folder = elOf(key);
      const head = folder?.querySelector<HTMLElement>(':scope > [data-head]');
      if (!folder || !head) continue;
      const id = idOf(key);
      const headTop = topOf(head);
      const headBottom = headTop + head.offsetHeight;
      if (middle >= headTop && middle <= headBottom) {
        // Sur l'en-tête de son propre dossier : simplement en tête du dossier.
        return id === dragGroup ? { group: id } : { folder: id };
      }
      const children = folder.querySelector<HTMLElement>(':scope > [data-children]');
      if (children && middle > headBottom && middle <= topOf(children) + children.offsetHeight) {
        return { group: id };
      }
    }
    return { group: null };
  }

  async function onDragMove(event: PointerEvent) {
    if (dragKey === null || !listEl) return;
    const el = elOf(dragKey);
    if (!el) return;
    pointer = event;

    const top = pointerY(event) - grabDelta;
    const middle = top + el.offsetHeight / 2;
    // Un dossier reste dans la liste principale ; une tâche peut changer de groupe.
    const target: { folder: number } | { group: Group } = isProjectKey(dragKey)
      ? { group: null }
      : taskTarget(middle);
    dropFolder = 'folder' in target ? target.folder : null;

    if ('group' in target) {
      // Nouvelle place : nombre de voisins du groupe dont le milieu est au-dessus.
      const others =
        target.group === dragGroup
          ? dragOrder.filter((key) => key !== dragKey)
          : activeKeys(target.group);
      const index = others.filter((key) => {
        const other = elOf(key);
        return other !== null && middleOf(other) < middle;
      }).length;
      if (target.group !== dragGroup || index !== dragOrder.indexOf(dragKey)) {
        others.splice(index, 0, dragKey);
        dragGroup = target.group;
        dragOrder = others;
        await tick();
      }
    }

    if (dragKey === null) return; // lâché pendant l'attente
    const current = elOf(dragKey); // nouvel élément s'il a changé de groupe
    if (current) dragOffset = offsetFor(current, top);
  }

  function onDragEnd() {
    window.removeEventListener('pointermove', onDragMove);
    window.removeEventListener('pointerup', onDragEnd);
    window.removeEventListener('pointercancel', onDragEnd);
    cancelAnimationFrame(scrollFrame);
    pointer = null;
    document.body.classList.remove('dragging');

    const key = dragKey;
    const folder = dropFolder;
    const group = dragGroup;
    const order = dragOrder;
    dragKey = null;
    dropFolder = null;
    dragOrder = [];
    dragOffset = 0;
    if (key === null) return;

    if (!isProjectKey(key) && folder !== null) {
      // Lâchée sur un dossier : à la fin du projet.
      const end = [...activeKeys(folder).filter((other) => other !== key), key];
      tracker.moveTask(idOf(key), folder, end.map(itemOf));
    } else if (!isProjectKey(key) && group !== sourceGroup) {
      tracker.moveTask(idOf(key), group, order.map(itemOf));
    } else if (order.join(',') !== startOrder.join(',')) {
      tracker.reorder(group, order.map(itemOf));
    }
  }

  /** Flèches ↑/↓ sur une poignée : monte ou descend l'élément d'un cran dans son groupe. */
  function moveBy(key: Key, direction: -1 | 1) {
    const group = groupOfKey(key);
    const keys = activeKeys(group);
    const from = keys.indexOf(key);
    const to = from + direction;
    if (from < 0 || to < 0 || to >= keys.length) return;
    [keys[from], keys[to]] = [keys[to], keys[from]];
    tracker.reorder(group, keys.map(itemOf));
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
        ongrab={(event) => grab('t' + task.id, event)}
        onmove={(direction) => moveBy('t' + task.id, direction)}
      />
    {/snippet}

    {#if root.length > 0}
      <ul class="list" bind:this={listEl}>
        {#each shownRoot as key (key)}
          <li
            class:folder={isProjectKey(key)}
            class:item={!isProjectKey(key)}
            class:dragged={dragKey === key}
            data-key={key}
            style:transform={dragKey === key ? `translateY(${dragOffset}px)` : null}
            animate:move={{ duration: dragKey === key ? 0 : 160 }}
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
                    ongrab={(event) => grab(key, event)}
                    onmove={(direction) => moveBy(key, direction)}
                  />
                </div>
                {#if isOpen(project.id)}
                  <ul class="children" data-children transition:slide={{ duration: 150 }}>
                    {#each shownTasks(project.id) as task (task.id)}
                      <li
                        class="item"
                        class:dragged={dragKey === 't' + task.id}
                        data-key={'t' + task.id}
                        style:transform={dragKey === 't' + task.id
                          ? `translateY(${dragOffset}px)`
                          : null}
                        animate:move={{ duration: dragKey === 't' + task.id ? 0 : 160 }}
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
