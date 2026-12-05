<script lang="ts">
  // Résumé flottant d'un jour : total, puis chaque tâche avec son temps.
  // Sans `onclose`, c'est une simple info-bulle de survol : pas de bouton, ne capte pas la souris.
  import { formatHm, formatLongDay } from '../lib/format';
  import type { DayDetail } from '../lib/types';
  import Icon from './Icon.svelte';
  import Marquee from './Marquee.svelte';

  let {
    detail,
    x,
    y,
    below,
    containerWidth,
    onclose,
  }: {
    detail: DayDetail;
    /** Centre horizontal de la case cliquée, dans le conteneur. */
    x: number;
    /** Bord de la case (bas si below, haut sinon), dans le conteneur. */
    y: number;
    below: boolean;
    containerWidth: number;
    onclose?: () => void;
  } = $props();

  const WIDTH = 260;
  const left = $derived(Math.max(0, Math.min(containerWidth - WIDTH, x - WIDTH / 2)));
</script>

<div
  class="popover"
  class:above={!below}
  class:hover={!onclose}
  style:left="{left}px"
  style:top="{y}px"
  style:width="{WIDTH}px"
  role={onclose ? 'dialog' : 'tooltip'}
  aria-label="Résumé du {formatLongDay(detail.day)}"
>
  <header>
    <span class="date">{formatLongDay(detail.day)}</span>
    {#if onclose}
      <button class="close" onclick={onclose} aria-label="Fermer">
        <Icon name="close" size={13} />
      </button>
    {/if}
  </header>

  <div class="total">{formatHm(detail.totalMs)}</div>

  {#if detail.totalMs < 60_000}
    <p class="empty">Pas d'étude ce jour-là.</p>
  {:else if detail.tasks.length === 0}
    <p class="empty">Aucune tâche lancée ce jour-là.</p>
  {:else}
    <ul>
      {#each detail.tasks as task, index (index)}
        <li>
          <span class="title"><Marquee text={task.title} mode="hover" /></span>
          <span class="time">{formatHm(task.ms)}</span>
        </li>
      {/each}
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
</style>
