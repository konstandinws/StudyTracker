<script lang="ts">
  // En-tête d'un projet dans la liste des tâches : un dossier qui s'ouvre et se ferme.
  import { formatClock } from '../lib/format';
  import { tracker } from '../lib/tracker.svelte';
  import type { ProjectView } from '../lib/types';
  import Icon from './Icon.svelte';

  let {
    project,
    open,
    done,
    total,
    dropTarget = false,
    ongrab,
    onmove,
  }: {
    project: ProjectView;
    open: boolean;
    /** Tâches terminées / total du projet. */
    done: number;
    total: number;
    /** Une tâche glissée est au-dessus : la lâcher la range dans ce projet. */
    dropTarget?: boolean;
    /** Début d'un glisser-déposer depuis la poignée. */
    ongrab?: (event: PointerEvent) => void;
    /** Déplacement au clavier (flèches ↑/↓ sur la poignée). */
    onmove?: (direction: -1 | 1) => void;
  } = $props();

  const live = $derived(tracker.running && tracker.currentTask?.projectId === project.id);

  function onGripKey(event: KeyboardEvent) {
    if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
      event.preventDefault();
      onmove?.(event.key === 'ArrowUp' ? -1 : 1);
    }
  }
</script>

<div class="folder" class:open class:live class:drop={dropTarget}>
  <button
    class="grip"
    aria-label="Déplacer le projet (glisser, ou flèches haut et bas)"
    title="Glisser pour déplacer"
    onpointerdown={(event) => ongrab?.(event)}
    onkeydown={onGripKey}
  >
    <Icon name="grip" size={14} />
  </button>

  <button
    class="toggle"
    aria-expanded={open}
    title={open ? 'Fermer le dossier' : 'Ouvrir le dossier'}
    onclick={() => tracker.toggleProject(project.id)}
  >
    <span class="icon"><Icon name={open ? 'folder-open' : 'folder'} size={18} /></span>
    <span class="name">{project.name}</span>
    <span class="count">{total > 0 ? `${done}/${total}` : ''}</span>
    <span class="time">{formatClock(tracker.projectMs(project))}</span>
  </button>

  <button
    class="more"
    aria-label="Ouvrir le projet {project.name}"
    title="Ouvrir le projet"
    onclick={() => tracker.openProject(project.id)}
  >
    <Icon name="more" size={16} />
  </button>
  <span></span>
</div>

<style>
  .folder {
    display: grid;
    /* mêmes colonnes à droite qu'une tâche : les temps restent alignés */
    grid-template-columns: 16px minmax(0, 1fr) 28px 22px;
    align-items: center;
    gap: 10px;
    padding: 7px 8px 7px 4px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid transparent;
  }

  .folder.live {
    border-color: var(--live);
  }

  .folder.drop {
    border-color: var(--live);
    background: var(--surface-2);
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

  .folder:hover .grip,
  .grip:focus-visible {
    opacity: 1;
  }

  .toggle {
    min-width: 0;
    display: grid;
    grid-template-columns: 20px minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 10px;
    text-align: left;
  }

  .icon {
    display: grid;
    place-items: center;
    color: var(--muted);
  }

  .open .icon,
  .toggle:hover .icon {
    color: var(--text);
  }

  .name {
    min-width: 0;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .count {
    font-size: 12px;
    color: var(--muted);
  }

  .time {
    font: 500 12.5px var(--font-digits);
    font-variant-numeric: tabular-nums;
    color: var(--muted);
  }

  .live .time {
    color: var(--live);
  }

  .more {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--muted);
    opacity: 0;
  }

  .folder:hover .more,
  .more:focus-visible {
    opacity: 1;
  }

  .more:hover {
    background: var(--surface-2);
    color: var(--text);
  }
</style>
