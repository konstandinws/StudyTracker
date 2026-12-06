<script lang="ts" module>
  import type { DayTask } from '../lib/types';

  /** Mois survolé : de quoi remplir son résumé, et la ligne sous la souris. */
  export interface MonthHover {
    title: string;
    totalMs: number;
    tasks: DayTask[];
    row: HTMLElement;
  }
</script>

<script lang="ts">
  // Récapitulatif par mois, à côté de la heatmap : une ligne par mois de la période,
  // avec son total et une barre (sans barre en mode compact, quand la place manque).
  // Survoler un mois montre le temps de ses tâches.
  // Un mois coupé par le début de la période ne compte que ses jours affichés.
  import { untrack } from 'svelte';
  import { api } from '../lib/api';
  import { dateFromKey, dayKey, formatDateRange, formatHm, formatMonth } from '../lib/format';
  import { tracker } from '../lib/tracker.svelte';
  import type { RangeDetail } from '../lib/types';

  let {
    values,
    today,
    from,
    to,
    compact = false,
    onhover,
  }: {
    /** Temps d'étude par jour ("2026-11-06" → ms), comme la heatmap. */
    values: Map<string, number>;
    today: string;
    /** Premier et dernier jour de la période, inclus. */
    from: string;
    to: string;
    /** Seulement le mois et ses heures, sur des lignes plus serrées. */
    compact?: boolean;
    onhover: (month: MonthHover | null) => void;
  } = $props();

  const MIN_MS = 60_000;
  const MONTHS = ['janv.', 'févr.', 'mars', 'avr.', 'mai', 'juin', 'juil.', 'août', 'sept.', 'oct.', 'nov.', 'déc.'];

  /** Mois de la période, du plus ancien au plus récent, réduits à la période. */
  const months = $derived.by(() => {
    const list: { key: string; from: string; to: string; name: string; title: string }[] = [];
    const end = dateFromKey(to);
    const cursor = dateFromKey(from);
    cursor.setDate(1);
    while (cursor <= end) {
      const first = dayKey(cursor);
      const last = dayKey(new Date(cursor.getFullYear(), cursor.getMonth() + 1, 0, 12));
      const start = first < from ? from : first;
      const stop = last > to ? to : last;
      list.push({
        key: first.slice(0, 7),
        from: start,
        to: stop,
        name: MONTHS[cursor.getMonth()],
        // Mois coupé au début de la période : on précise les jours comptés
        title: start === first ? formatMonth(first) : formatDateRange(start, stop),
      });
      cursor.setMonth(cursor.getMonth() + 1);
    }
    return list;
  });

  const totals = $derived(
    months.map((month) => {
      let ms = 0;
      for (const [day, dayMs] of values) if (day >= month.from && day <= month.to) ms += dayMs;
      return ms;
    }),
  );
  const max = $derived(Math.max(...totals, 1));

  /** Tâches de chaque mois ("2026-11" → résumé), rechargées avec l'historique. */
  let details = $state(new Map<string, RangeDetail>());
  let request = 0;

  $effect(() => {
    const list = months;
    void values;
    untrack(() => load(list));
  });

  async function load(list: typeof months) {
    const id = ++request;
    try {
      const loaded = await Promise.all(list.map((month) => api.getRangeDetail(month.from, month.to)));
      if (id !== request) return; // une autre période a été demandée entre-temps
      details = new Map(list.map((month, index) => [month.key, loaded[index]]));
    } catch (error) {
      tracker.error = String(error);
    }
  }

  function show(index: number, row: HTMLElement) {
    const month = months[index];
    const detail = details.get(month.key);
    onhover({
      title: month.title,
      totalMs: detail?.totalMs ?? totals[index],
      tasks: detail?.tasks ?? [],
      row,
    });
  }

  function hide() {
    onhover(null);
  }
</script>

<section class="months" class:compact aria-label="Heures par mois">
  <h3>Par mois</h3>
  {#each months as month, index (month.key)}
    {@const ms = totals[index]}
    <button
      class="row"
      class:current={today >= month.from && today <= month.to}
      aria-label="{month.title} : {ms >= MIN_MS ? formatHm(ms) : 'rien'}"
      onmouseenter={(event) => show(index, event.currentTarget)}
      onmouseleave={hide}
      onfocus={(event) => show(index, event.currentTarget)}
      onblur={hide}
    >
      <span class="name">{month.name}</span>
      {#if !compact}
        <span class="track">
          <span class="fill" style:width="{(ms / max) * 100}%"></span>
        </span>
      {/if}
      <span class="time" class:none={ms < MIN_MS}>{ms >= MIN_MS ? formatHm(ms) : '—'}</span>
    </button>
  {/each}
</section>

<style>
  .months {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  /* Même hauteur que les noms de mois de la heatmap : les lignes s'alignent sur la grille */
  h3 {
    margin: 0 0 1px;
    padding: 0 6px;
    font: 500 9.5px/15px var(--font-digits);
    color: var(--muted);
  }

  .row {
    display: grid;
    grid-template-columns: 34px minmax(0, 1fr) 48px;
    align-items: center;
    gap: 10px;
    height: 24px;
    padding: 0 6px;
    border-radius: 6px;
  }

  .row:hover,
  .row:focus-visible {
    background: var(--surface-2);
  }

  .row:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .name {
    text-align: left;
    font: 500 11px var(--font-digits);
    color: var(--muted);
  }

  .row.current .name {
    font-weight: 700;
    color: var(--text);
  }

  .track {
    height: 6px;
    border-radius: 3px;
    background: var(--heat-0);
    overflow: hidden;
  }

  .fill {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: var(--heat-max);
    transition: width 0.3s ease;
  }

  .time {
    text-align: right;
    font: 600 12px var(--font-digits);
    font-variant-numeric: tabular-nums;
  }

  .time.none {
    color: var(--muted);
  }

  /* Compact (6 mois) : jusqu'à 7 lignes dans la hauteur de la heatmap, aussi étroit
     que possible. Le fond de survol déborde un peu : le texte reste aligné sur le titre. */
  .compact {
    gap: 1px;
  }

  .compact h3 {
    padding: 0;
  }

  .compact .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    height: 16px;
    padding: 0 4px;
    margin: 0 -4px;
    border-radius: 4px;
  }

  .compact .name {
    font-family: inherit;
  }

  .compact .time {
    font-size: 11px;
  }
</style>
