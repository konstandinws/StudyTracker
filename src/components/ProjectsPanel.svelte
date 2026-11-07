<script lang="ts">
  // Liste des projets, dans le même ordre que les dossiers du Chrono. Un clic ouvre le projet.
  import { formatDate, formatHm } from '../lib/format';
  import { tracker } from '../lib/tracker.svelte';
  import Icon from './Icon.svelte';

  const projects = $derived(tracker.projects);

  /** Tâches terminées / total, par projet. */
  const counts = $derived.by(() => {
    const map = new Map<number, { done: number; total: number }>();
    for (const task of tracker.snap?.tasks ?? []) {
      if (task.projectId === null) continue;
      const count = map.get(task.projectId) ?? { done: 0, total: 0 };
      count.total += 1;
      if (task.done) count.done += 1;
      map.set(task.projectId, count);
    }
    return map;
  });

  /** Projet de la tâche qui tourne en ce moment. */
  const liveProjectId = $derived(tracker.running ? (tracker.currentTask?.projectId ?? null) : null);

  function progressLabel(done: number, total: number): string {
    if (total === 0) return 'Aucune tâche';
    return `${done}/${total} ${total > 1 ? 'tâches terminées' : 'tâche terminée'}`;
  }
</script>

<div class="projects">
  <div class="head">
    <p class="summary">
      <strong>{projects.length}</strong>
      {projects.length > 1 ? 'projets' : 'projet'}
    </p>
    <button class="new" onclick={tracker.openNewProject}>
      <Icon name="folder-plus" size={16} />
      Nouveau projet
    </button>
  </div>

  {#if projects.length > 0}
    <ul class="list">
      {#each projects as project (project.id)}
        {@const count = counts.get(project.id) ?? { done: 0, total: 0 }}
        <li>
          <button
            class="card"
            class:live={liveProjectId === project.id}
            onclick={() => tracker.openProject(project.id)}
          >
            <span class="top-line">
              <span class="name">{project.name}</span>
              <span class="time">{formatHm(tracker.projectMs(project))}</span>
            </span>
            <span class="date">Commencé le {formatDate(project.createdAt)}</span>
            {#if project.description}
              <span class="description">{project.description}</span>
            {/if}
            <span class="progress">
              <span class="bar">
                <span
                  class="fill"
                  style:width="{count.total > 0 ? (count.done / count.total) * 100 : 0}%"
                ></span>
              </span>
              <span class="count">{progressLabel(count.done, count.total)}</span>
            </span>
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <div class="empty">
      <Icon name="folder" size={30} />
      <p>Aucun projet pour l'instant.</p>
      <p class="muted">
        Un projet regroupe des tâches : un partiel, un mémoire, un chapitre… Crée-le ici ou avec
        l'icône à côté du champ « Ajouter une tâche ».
      </p>
    </div>
  {/if}
</div>

<style>
  .projects {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .summary {
    margin: 0;
    font-size: 13.5px;
  }

  .summary strong {
    font: 700 15px var(--font-digits);
  }

  .new {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 6px 12px;
    border-radius: 9px;
    font-size: 13px;
    font-weight: 600;
    background: var(--accent);
    color: var(--accent-ink);
  }

  .new:hover {
    opacity: 0.85;
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0 2px 0 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    overflow-y: auto;
    min-height: 0;
  }

  .card {
    width: 100%;
    display: grid;
    gap: 6px;
    padding: 12px 14px;
    text-align: left;
    border-radius: var(--radius);
    border: 1px solid var(--line);
    background: var(--surface);
  }

  .card:hover {
    background: var(--surface-2);
  }

  .card.live {
    border-color: var(--live);
  }

  .top-line {
    display: flex;
    align-items: baseline;
    gap: 12px;
    min-width: 0;
  }

  .name {
    flex: 1;
    min-width: 0;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .time {
    font: 600 13px var(--font-digits);
    font-variant-numeric: tabular-nums;
    color: var(--muted);
  }

  .live .time {
    color: var(--live);
  }

  .date {
    font-size: 12px;
    color: var(--muted);
  }

  .description {
    font-size: 13px;
    color: var(--muted);
    white-space: pre-line;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .progress {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 2px;
  }

  .bar {
    flex: 1;
    height: 4px;
    border-radius: 2px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .fill {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--accent);
    transition: width 0.2s ease;
  }

  .count {
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
  }

  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 0 24px 40px;
    text-align: center;
    color: var(--muted);
  }

  .empty p {
    margin: 0;
    color: var(--text);
  }

  .empty p.muted {
    max-width: 320px;
    font-size: 13px;
    color: var(--muted);
  }
</style>
