<script lang="ts">
  import { tracker } from '../lib/tracker.svelte';
  import { formatClock } from '../lib/format';
  import type { TaskView } from '../lib/types';
  import Icon from './Icon.svelte';

  let {
    task,
    ongrab,
    onmove,
    sortable = true,
    showProject = true,
  }: {
    task: TaskView;
    /** Début d'un glisser-déposer depuis la poignée. */
    ongrab?: (event: PointerEvent) => void;
    /** Déplacement au clavier (flèches ↑/↓ sur la poignée). */
    onmove?: (direction: -1 | 1) => void;
    /** Affiche la poignée de glisser-déposer. */
    sortable?: boolean;
    /** Affiche le nom du projet de la tâche. */
    showProject?: boolean;
  } = $props();

  const project = $derived(showProject ? tracker.project(task.projectId) : null);

  function onGripKey(event: KeyboardEvent) {
    if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
      event.preventDefault();
      onmove?.(event.key === 'ArrowUp' ? -1 : 1);
    }
  }

  const isCurrent = $derived(tracker.snap?.currentTaskId === task.id);
  const isLive = $derived(isCurrent && tracker.running);

  let editing = $state(false);
  let draft = $state('');
  let confirmingDelete = $state(false);
  let confirmTimer: ReturnType<typeof setTimeout> | undefined;

  function startEditing() {
    if (task.done) return;
    draft = task.title;
    editing = true;
  }

  async function finishEditing() {
    if (!editing) return;
    editing = false;
    const title = draft.trim();
    if (title && title !== task.title) await tracker.renameTask(task.id, title);
  }

  function onEditKey(event: KeyboardEvent) {
    if (event.key === 'Enter') finishEditing();
    else if (event.key === 'Escape') {
      event.preventDefault(); // dans la fenêtre de projet : annule le renommage, pas la fenêtre
      editing = false;
    }
  }

  // Suppression en deux clics, pour éviter les accidents.
  function onDelete() {
    if (confirmingDelete) {
      clearTimeout(confirmTimer);
      tracker.deleteTask(task.id);
      return;
    }
    confirmingDelete = true;
    confirmTimer = setTimeout(() => (confirmingDelete = false), 3000);
  }

  function focusAndSelect(node: HTMLInputElement) {
    node.focus();
    node.select();
  }
</script>

<div
  class="task"
  class:current={isCurrent}
  class:live={isLive}
  class:done={task.done}
  class:unsortable={!sortable}
>
  {#if !sortable}
    <!-- pas de poignée, ni de place pour elle -->
  {:else if task.done}
    <span></span>
  {:else}
    <button
      class="grip"
      aria-label="Déplacer la tâche (glisser, ou flèches haut et bas)"
      title="Glisser pour déplacer"
      onpointerdown={(event) => ongrab?.(event)}
      onkeydown={onGripKey}
    >
      <Icon name="grip" size={14} />
    </button>
  {/if}

  <button
    class="check"
    aria-pressed={task.done}
    aria-label={task.done ? 'Rouvrir la tâche' : 'Marquer comme terminée'}
    onclick={() => tracker.setDone(task.id, !task.done)}
  >
    <Icon name="check" size={13} />
  </button>

  {#if editing}
    <input
      class="title-input"
      bind:value={draft}
      onkeydown={onEditKey}
      onblur={finishEditing}
      use:focusAndSelect
      maxlength="200"
      aria-label="Nouveau titre"
    />
  {:else}
    <span class="name">
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <span class="title" ondblclick={startEditing} title="Double-clic pour renommer">{task.title}</span>
      {#if project}
        <button
          class="project"
          onclick={() => tracker.openProject(project.id)}
          title="Projet : {project.name}"
        >
          {project.name}
        </button>
      {/if}
    </span>
  {/if}

  <span class="time">{formatClock(tracker.taskMs(task))}</span>

  {#if task.done}
    <span></span>
  {:else if isLive}
    <button class="round" aria-label="Arrêter la tâche" title="Arrêter" onclick={tracker.stopTask}>
      <Icon name="stop" size={12} />
    </button>
  {:else}
    <button
      class="round"
      aria-label="Lancer la tâche"
      title="Lancer"
      onclick={() => tracker.startTask(task.id)}
    >
      <Icon name="play" size={13} />
    </button>
  {/if}

  <button
    class="delete"
    class:confirm={confirmingDelete}
    aria-label="Supprimer la tâche"
    title="Supprimer"
    onclick={onDelete}
  >
    {#if confirmingDelete}Supprimer ?{:else}<Icon name="close" size={13} />{/if}
  </button>
</div>

<style>
  .task {
    display: grid;
    grid-template-columns: 16px 20px minmax(0, 1fr) auto 28px auto;
    align-items: center;
    gap: 10px;
    padding: 7px 8px 7px 4px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid transparent;
  }

  .task.unsortable {
    grid-template-columns: 20px minmax(0, 1fr) auto 28px auto;
    padding-left: 12px;
  }

  .task.current {
    border-color: var(--line);
  }

  .task.live {
    border-color: var(--live);
  }

  .grip {
    width: 16px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 4px;
    color: var(--muted);
    cursor: grab;
    touch-action: none; /* le glisser ne fait pas défiler la liste */
    opacity: 0.55;
  }

  .task:hover .grip,
  .grip:focus-visible {
    opacity: 1;
  }

  .check {
    width: 20px;
    height: 20px;
    border-radius: 6px;
    display: grid;
    place-items: center;
    color: transparent;
    box-shadow: inset 0 0 0 1.5px var(--muted);
  }

  .check:hover {
    color: var(--muted);
  }

  .check[aria-pressed='true'] {
    background: var(--accent);
    color: var(--accent-ink);
    box-shadow: none;
  }

  .name {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .project {
    flex: none;
    max-width: 45%;
    padding: 1px 8px;
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .project:hover {
    color: var(--text);
  }

  .done .title {
    text-decoration: line-through;
    color: var(--muted);
  }

  .title-input {
    min-width: 0;
    background: var(--surface-2);
    border: 0;
    border-radius: 6px;
    padding: 3px 6px;
    outline: 2px solid var(--accent);
  }

  .time {
    font: 500 12.5px var(--font-digits);
    font-variant-numeric: tabular-nums;
    color: var(--muted);
  }

  .live .time {
    color: var(--live);
  }

  .round {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--surface-2);
  }

  .round:hover {
    background: var(--accent);
    color: var(--accent-ink);
  }

  .delete {
    min-width: 22px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
    opacity: 0;
    white-space: nowrap;
  }

  .task:hover .delete,
  .delete:focus-visible,
  .delete.confirm {
    opacity: 1;
  }

  .delete:hover {
    color: var(--danger);
  }

  .delete.confirm {
    padding: 0 6px;
    color: var(--danger);
    background: var(--surface-2);
  }
</style>
