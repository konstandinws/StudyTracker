<script lang="ts" module>
  /** Largeur du résumé, en px. */
  export const POPOVER_WIDTH = 260;
</script>

<script lang="ts">
  // Résumé flottant d'un jour (ou d'un mois) : total, puis chaque tâche avec son temps.
  // Sans `onclose`, c'est une simple info-bulle de survol : pas de bouton, ne capte pas la souris.
  import { formatHm } from '../lib/format';
  import type { DayTask } from '../lib/types';
  import Icon from './Icon.svelte';
  import Marquee from './Marquee.svelte';

  let {
    title,
    totalMs,
    tasks,
    unit = 'jour',
    limit = Infinity,
    x,
    y,
    below,
    containerWidth,
    onclose,
  }: {
    /** "vendredi 6 novembre 2026", "novembre 2026"… */
    title: string;
    totalMs: number;
    tasks: DayTask[];
    /** Pour les messages vides : « ce jour-là », « ce mois-là ». */
    unit?: 'jour' | 'mois';
    /** Au-delà, les tâches restantes sont regroupées sur une ligne. */
    limit?: number;
    /** Centre horizontal de la case cliquée, dans le conteneur. */
    x: number;
    /** Bord de la case (bas si below, haut sinon), dans le conteneur. */
    y: number;
    below: boolean;
    containerWidth: number;
    onclose?: () => void;
  } = $props();

  const WIDTH = POPOVER_WIDTH;
  const left = $derived(Math.max(0, Math.min(containerWidth - WIDTH, x - WIDTH / 2)));
  const shown = $derived(tasks.slice(0, limit));
  const rest = $derived(tasks.slice(shown.length));
  const restMs = $derived(rest.reduce((sum, task) => sum + task.ms, 0));
</script>

<div
  class="popover"
  class:above={!below}
  class:hover={!onclose}
  style:left="{left}px"
  style:top="{y}px"
  style:width="{WIDTH}px"
  role={onclose ? 'dialog' : 'tooltip'}
  aria-label="Résumé : {title}"
>
  <header>
    <span class="date">{title}</span>
    {#if onclose}
      <button class="close" onclick={onclose} aria-label="Fermer">
        <Icon name="close" size={13} />
      </button>
    {/if}
  </header>

  <div class="total">{formatHm(totalMs)}</div>

  {#if totalMs < 60_000}
    <p class="empty">Pas d'étude ce {unit}-là.</p>
  {:else if tasks.length === 0}
    <p class="empty">Aucune tâche lancée ce {unit}-là.</p>
  {:else}
    <ul>
      {#each shown as task, index (index)}
        <li>
          <span class="title"><Marquee text={task.title} mode="hover" /></span>
          <span class="time">{formatHm(task.ms)}</span>
        </li>
      {/each}
      {#if rest.length > 0}
        <li class="more">
          <span class="title">+ {rest.length} {rest.length > 1 ? 'autres tâches' : 'autre tâche'}</span>
          <span class="time">{formatHm(restMs)}</span>
        </li>
      {/if}
    </ul>
  {/if}
</div>

<style>
  .popover {
    position: absolute;
    z-index: 10;
    display: grid;
    /* largeur fixe : les noms longs sont coupés, jamais de débordement */
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    padding: 12px 14px 14px;
    border-radius: var(--radius);
    border: 1px solid var(--line);
    background: var(--surface-solid);
    box-shadow: 0 14px 36px var(--shadow);
  }

  .popover.above {
    transform: translateY(-100%);
  }

  .popover.hover {
    pointer-events: none;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .date {
    font-size: 12.5px;
    color: var(--muted);
  }

  .date::first-letter {
    text-transform: uppercase;
  }

  .close {
    width: 24px;
    height: 24px;
    flex: none;
    border-radius: 6px;
    display: grid;
    place-items: center;
    color: var(--muted);
  }

  .close:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .total {
    font: 700 26px/1 var(--font-digits);
    font-variant-numeric: tabular-nums;
  }

  .empty {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 8px 0 0;
    border-top: 1px solid var(--line);
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }

  li {
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 12px;
    font-size: 13px;
  }

  .title {
    flex: 1;
    min-width: 0;
  }

  .time {
    font: 600 12.5px var(--font-digits);
    font-variant-numeric: tabular-nums;
    color: var(--muted);
  }

  .more .title {
    color: var(--muted);
  }
</style>
