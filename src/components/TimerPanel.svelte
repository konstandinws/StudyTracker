<script lang="ts">
  import { tick } from 'svelte';
  import { flip } from 'svelte/animate';
  import { tracker } from '../lib/tracker.svelte';
  import { formatClock, formatDay } from '../lib/format';
  import type { TaskView } from '../lib/types';
  import Icon from './Icon.svelte';
  import TaskRow from './TaskRow.svelte';

  let newTitle = $state('');

  // ---------- Glisser-déposer des tâches ----------
  // La tâche saisie suit la souris ; dès qu'elle passe la moitié d'une voisine,
  // l'ordre change et les autres glissent à leur nouvelle place.
  // Les tâches terminées restent en bas et ne se déplacent pas.

  const EDGE_PX = 28; // près du bord de la liste : défilement automatique
  const SCROLL_STEP_PX = 8;

  let listEl = $state<HTMLElement>();
  let dragId = $state<number | null>(null);
  let dragOrder = $state<number[] | null>(null); // ordre provisoire pendant le glisser
  let dragOffset = $state(0); // décalage vertical de la tâche saisie
  let grabDelta = 0; // où la tâche a été saisie, depuis son bord haut
  let startOrder: number[] = [];

  const tasks = $derived(tracker.snap?.tasks ?? []);
  const activeIds = $derived(tasks.filter((task) => !task.done).map((task) => task.id));

  const shownTasks = $derived.by((): TaskView[] => {
    if (!dragOrder) return tasks;
    const byId = new Map(tasks.map((task) => [task.id, task]));
    const moved = dragOrder.map((id) => byId.get(id)).filter((task) => task !== undefined);
    return [...moved, ...tasks.filter((task) => !dragOrder!.includes(task.id))];
  });

  function itemOf(id: number) {
    return listEl?.querySelector<HTMLElement>(`[data-id="${id}"]`) ?? null;
  }

  /** Position du pointeur dans le contenu de la liste (défilement compris). */
  function pointerY(event: PointerEvent): number {
    if (!listEl) return 0;
    return event.clientY - listEl.getBoundingClientRect().top + listEl.scrollTop;
  }

  function grab(id: number, event: PointerEvent) {
    if (event.button !== 0 || !listEl) return;
    const item = itemOf(id);
    if (!item) return;
    event.preventDefault();
    startOrder = [...activeIds];
    dragOrder = [...activeIds];
    dragId = id;
    dragOffset = 0;
    grabDelta = pointerY(event) - item.offsetTop;
    document.body.classList.add('dragging');
    window.addEventListener('pointermove', onDragMove);
    window.addEventListener('pointerup', onDragEnd);
    window.addEventListener('pointercancel', onDragEnd);
  }

  async function onDragMove(event: PointerEvent) {
    if (dragId === null || !dragOrder || !listEl) return;
    const item = itemOf(dragId);
    if (!item) return;

    // Défilement automatique près des bords
    const box = listEl.getBoundingClientRect();
    if (event.clientY < box.top + EDGE_PX) listEl.scrollTop -= SCROLL_STEP_PX;
    else if (event.clientY > box.bottom - EDGE_PX) listEl.scrollTop += SCROLL_STEP_PX;

    // Nouvelle place : nombre de voisines dont le milieu est au-dessus du milieu de la tâche saisie.
    // offsetTop ignore les animations en cours, ce qui évite les sauts.
    const top = pointerY(event) - grabDelta;
    const middle = top + item.offsetHeight / 2;
    const others = dragOrder.filter((id) => id !== dragId);
    let index = 0;
    for (const id of others) {
      const other = itemOf(id);
      if (other && other.offsetTop + other.offsetHeight / 2 < middle) index++;
    }
    if (index !== dragOrder.indexOf(dragId)) {
      others.splice(index, 0, dragId);
      dragOrder = others;
      await tick();
    }
    dragOffset = top - item.offsetTop;
  }

  function onDragEnd() {
    window.removeEventListener('pointermove', onDragMove);
    window.removeEventListener('pointerup', onDragEnd);
    window.removeEventListener('pointercancel', onDragEnd);
    document.body.classList.remove('dragging');
    const finalOrder = dragOrder;
    if (finalOrder && finalOrder.join(',') !== startOrder.join(',')) {
      tracker.reorderTasks(finalOrder);
    }
    dragId = null;
    dragOrder = null;
    dragOffset = 0;
  }

  /** Flèches ↑/↓ sur la poignée : monte ou descend la tâche d'un cran. */
  function moveBy(id: number, direction: -1 | 1) {
    const ids = [...activeIds];
    const from = ids.indexOf(id);
    const to = from + direction;
    if (from < 0 || to < 0 || to >= ids.length) return;
    [ids[from], ids[to]] = [ids[to], ids[from]];
    tracker.reorderTasks(ids);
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
    {#if tasks.length > 0}
      <ul bind:this={listEl}>
        {#each shownTasks as task (task.id)}
          <li
            class="item"
            class:dragged={dragId === task.id}
            data-id={task.id}
            style:transform={dragId === task.id ? `translateY(${dragOffset}px)` : null}
            animate:flip={{ duration: dragId === task.id ? 0 : 160 }}
          >
            <TaskRow
              {task}
              ongrab={(event) => grab(task.id, event)}
              onmove={(direction) => moveBy(task.id, direction)}
            />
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

  .tasks ul {
    /* position: relative → offsetTop des tâches mesuré depuis la liste */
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

  .item {
    /* au lâcher, la tâche glisse jusqu'à sa place */
    transition: transform 0.15s ease;
  }

  .item.dragged {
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
