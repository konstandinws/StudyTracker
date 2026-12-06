<script lang="ts">
  import { untrack } from 'svelte';
  import { api } from '../lib/api';
  import { dayKey, formatHm, formatLongDay } from '../lib/format';
  import { MONTH_CHOICES, periodBounds, periodLabel, samePeriod, type HistoryPeriod } from '../lib/period';
  import { tracker } from '../lib/tracker.svelte';
  import type { DayDetail, DayTask } from '../lib/types';
  import DayPopover, { POPOVER_WIDTH } from './DayPopover.svelte';
  import Heatmap from './Heatmap.svelte';
  import MonthSummary, { type MonthHover } from './MonthSummary.svelte';
  import WeekChart from './WeekChart.svelte';

  /** Au survol d'un mois, au plus autant de tâches dans son résumé. */
  const MONTH_TASK_LIMIT = 8;

  /** L'historique (aujourd'hui compris) se rafraîchit toutes les heures. */
  const REFRESH_EVERY_MS = 60 * 60 * 1000;

  let container = $state<HTMLElement>();
  let selected = $state<{ detail: DayDetail; x: number; y: number; below: boolean } | null>(null);

  // Charge l'historique à l'ouverture de l'onglet et à chaque changement de jour…
  const dayStart = $derived(tracker.snap?.dayStart);
  $effect(() => {
    void dayStart;
    untrack(() => tracker.loadHistory());
  });

  // …puis toutes les heures tant que l'onglet est ouvert.
  $effect(() => {
    const timer = setInterval(() => tracker.loadHistory(), REFRESH_EVERY_MS);
    return () => clearInterval(timer);
  });

  const today = $derived(dayKey(new Date(tracker.now)));
  const period = $derived(tracker.historyPeriod);
  const bounds = $derived(periodBounds(period, today));

  const values = $derived.by(() => {
    const map = new Map<string, number>();
    for (const day of tracker.history) {
      if (day.day >= bounds.from && day.day <= bounds.to) map.set(day.day, day.totalMs);
    }
    return map;
  });

  const totalMs = $derived([...values.values()].reduce((sum, ms) => sum + ms, 0));
  const studiedDays = $derived([...values.values()].filter((ms) => ms >= 60_000).length);

  /** Sur 3 et 6 mois, la heatmap laisse de la place à droite : on y met le récap par mois
   *  (sur 6 mois, il reste peu de place : seulement les mois et leurs heures). */
  const showMonths = $derived(period.kind === 'months' && period.months !== 12);
  const compactMonths = $derived(period.kind === 'months' && period.months === 6);

  /** Résumé du mois survolé, placé dans `container`. */
  let monthTip = $state<{
    title: string;
    totalMs: number;
    tasks: DayTask[];
    x: number;
    y: number;
  } | null>(null);

  function hoverMonth(month: MonthHover | null) {
    if (!month || !container) {
      monthTip = null;
      return;
    }
    const box = container.getBoundingClientRect();
    const rect = month.row.getBoundingClientRect();
    const room = rect.left - box.left;
    const summary = { title: month.title, totalMs: month.totalMs, tasks: month.tasks };
    // À gauche de la ligne, par-dessus la heatmap (calé sur le bord gauche s'il manque
    // quelques pixels : il mord alors sur la marge de la ligne, pas sur son texte) ;
    // sous la ligne s'il n'y a vraiment pas la place.
    monthTip =
      room >= POPOVER_WIDTH - 4
        ? { ...summary, x: room - 12 - POPOVER_WIDTH / 2, y: rect.top - box.top - 4 }
        : { ...summary, x: room + rect.width / 2, y: rect.bottom - box.top + 6 };
  }

  function choose(next: HistoryPeriod) {
    selected = null;
    monthTip = null;
    if (!samePeriod(next, period)) tracker.setHistoryPeriod(next);
  }

  async function openDay(day: string, cell: HTMLElement) {
    if (!container) return;
    try {
      const detail = await api.getDayDetail(day);
      const box = container.getBoundingClientRect();
      const rect = cell.getBoundingClientRect();
      // Sous la case si elle est dans la moitié haute, au-dessus sinon.
      const below = rect.top - box.top < box.height / 2;
      selected = {
        detail,
        x: rect.left - box.left + rect.width / 2,
        y: below ? rect.bottom - box.top + 8 : rect.top - box.top - 8,
        below,
      };
    } catch (error) {
      tracker.error = String(error);
    }
  }

  function close() {
    selected = null;
  }

  // Fermer avec Échap ou en cliquant ailleurs (sauf sur une autre case : elle ouvre son résumé).
  function onWindowPointerDown(event: PointerEvent) {
    if (!selected) return;
    const target = event.target as HTMLElement;
    if (target.closest('.popover-host') || target.closest('[data-day]')) return;
    close();
  }

  function onWindowKey(event: KeyboardEvent) {
    if (event.key === 'Escape') close();
  }
</script>

<svelte:window onpointerdown={onWindowPointerDown} onkeydown={onWindowKey} />

<div class="history" bind:this={container}>
  <div class="head">
    <p class="summary">
      <strong>{formatHm(totalMs)}</strong> d'étude {periodLabel(period)}
      <span class="muted">· {studiedDays} {studiedDays > 1 ? 'jours' : 'jour'}</span>
    </p>
    <div class="segmented" role="group" aria-label="Période">
      {#each MONTH_CHOICES as months (months)}
        <button
          aria-pressed={period.kind === 'months' && period.months === months}
          onclick={() => choose({ kind: 'months', months })}
        >
          {months} mois
        </button>
      {/each}
    </div>
  </div>

  <div class="card" class:split={showMonths} class:compact={compactMonths}>
    <div class="heat">
      <Heatmap {values} {today} from={bounds.from} to={bounds.to} onselect={openDay} onscroll={close} />
    </div>
    {#if showMonths}
      <div class="by-month">
        <MonthSummary
          {values}
          {today}
          from={bounds.from}
          to={bounds.to}
          compact={compactMonths}
          onhover={hoverMonth}
        />
      </div>
    {/if}
  </div>

  <div class="years" role="group" aria-label="Années">
    {#each tracker.historyYears as year (year)}
      <button
        aria-pressed={period.kind === 'year' && period.year === year}
        onclick={() => choose({ kind: 'year', year })}
      >
        {year}
      </button>
    {/each}
  </div>

  <p class="hint">Clique sur un jour pour voir le détail de ses tâches.</p>

  <div class="card">
    <WeekChart />
  </div>

  {#if selected}
    <div class="popover-host">
      <DayPopover
        title={formatLongDay(selected.detail.day)}
        totalMs={selected.detail.totalMs}
        tasks={selected.detail.tasks}
        x={selected.x}
        y={selected.y}
        below={selected.below}
        containerWidth={container?.clientWidth ?? 0}
        onclose={close}
      />
    </div>
  {/if}

  {#if monthTip}
    <DayPopover
      title={monthTip.title}
      totalMs={monthTip.totalMs}
      tasks={monthTip.tasks}
      unit="mois"
      limit={MONTH_TASK_LIMIT}
      x={monthTip.x}
      y={monthTip.y}
      below={true}
      containerWidth={container?.clientWidth ?? 0}
    />
  {/if}
</div>

<style>
  .history {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
  }

  .summary {
    margin: 0;
    font-size: 13.5px;
  }

  .summary strong {
    font: 700 15px var(--font-digits);
  }

  .muted {
    color: var(--muted);
  }

  .segmented {
    display: flex;
    padding: 2px;
    border-radius: 9px;
    background: var(--surface-2);
  }

  .segmented button,
  .years button {
    padding: 4px 10px;
    border-radius: 7px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--muted);
    white-space: nowrap;
  }

  .segmented button:hover,
  .years button:hover {
    color: var(--text);
  }

  .segmented button[aria-pressed='true'] {
    background: var(--surface-solid);
    color: var(--text);
    box-shadow: 0 1px 3px var(--shadow);
  }

  .years {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .years button {
    font-family: var(--font-digits);
  }

  .years button[aria-pressed='true'] {
    background: var(--accent);
    color: var(--accent-ink);
  }

  .card {
    padding: 12px 12px 8px;
    border-radius: var(--radius);
    border: 1px solid var(--line);
    background: var(--surface);
  }

  /* Heatmap à sa largeur, le récap par mois prend le reste */
  .card.split {
    display: flex;
    gap: 18px;
  }

  .split .heat {
    flex: 0 1 auto;
    min-width: 0;
  }

  .by-month {
    flex: 1 1 0;
    min-width: 0;
    padding-left: 16px;
    border-left: 1px solid var(--line);
  }

  /* 6 mois : le récap garde la largeur de son texte, collé à droite. Espacements serrés
     pour tenir à côté d'une heatmap de 28 semaines. S'il manque encore quelques pixels
     (mois à plus de 100 h), c'est le récap qui cède et mord sur la marge de la carte :
     la heatmap ne défile jamais. */
  .card.split.compact {
    gap: 6px;
    justify-content: space-between;
  }

  .compact .heat {
    flex: none;
  }

  .compact .by-month {
    flex: 0 1 auto;
    padding-left: 6px;
  }

  .hint {
    margin: 0;
    font-size: 12px;
    color: var(--muted);
  }
</style>
