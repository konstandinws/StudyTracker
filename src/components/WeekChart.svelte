<script lang="ts">
  // Histogramme d'une semaine (lundi → dimanche) : une barre par jour.
  // Les flèches changent de semaine ; survoler une barre affiche le résumé du jour.
  // Aujourd'hui suit le chrono en direct.
  import { untrack } from 'svelte';
  import { api } from '../lib/api';
  import {
    addDays,
    dateFromKey,
    dayKey,
    formatHm,
    formatLongDay,
    formatShortDay,
    formatWeek,
    mondayOf,
  } from '../lib/format';
  import { tracker } from '../lib/tracker.svelte';
  import type { DayDetail } from '../lib/types';
  import DayPopover from './DayPopover.svelte';
  import Icon from './Icon.svelte';

  const MIN_MS = 60_000; // en dessous d'une minute, le jour compte comme vide
  const HOUR_MS = 3_600_000;
  /** Écarts possibles entre deux graduations, en heures : on prend le plus petit
   *  qui donne au plus 4 graduations. */
  const STEPS = [0.25, 0.5, 1, 2, 3, 4, 6];
  const WEEKDAYS = ['lun.', 'mar.', 'mer.', 'jeu.', 'ven.', 'sam.', 'dim.'];

  let root = $state<HTMLElement>();
  /** 0 = cette semaine, 1 = la semaine dernière… */
  let offset = $state(0);
  /** Résumés des jours déjà chargés ("2026-11-30" → détail). */
  let details = $state(new Map<string, DayDetail>());
  /** Jour survolé, et où placer son résumé (dans `root`). */
  let hovered = $state<{ day: string; x: number; y: number } | null>(null);
  let request = 0;

  const today = $derived(dayKey(new Date(tracker.now)));
  const currentYear = $derived(dateFromKey(today).getFullYear());
  const start = $derived(addDays(mondayOf(today), -7 * offset));
  const days = $derived(Array.from({ length: 7 }, (_, index) => addDays(start, index)));
  /** On ne remonte pas avant la semaine du 1er janvier de la plus ancienne année étudiée. */
  const firstMonday = $derived(mondayOf(`${Math.min(...tracker.historyYears)}-01-01`));

  /** Temps de chaque jour (0 si moins d'une minute, ou à venir). */
  const totals = $derived(
    days.map((day) => {
      const ms = day === today ? tracker.mainMs : day < today ? (details.get(day)?.totalMs ?? 0) : 0;
      return ms >= MIN_MS ? ms : 0;
    }),
  );
  const weekMs = $derived(totals.reduce((sum, ms) => sum + ms, 0));
  const studiedDays = $derived(totals.filter((ms) => ms > 0).length);

  /** Haut de l'axe et graduations, en heures rondes (au moins 1 h). */
  const axis = $derived.by(() => {
    const maxHours = Math.max(HOUR_MS, ...totals) / HOUR_MS;
    const step = STEPS.find((s) => maxHours / s <= 4) ?? STEPS[STEPS.length - 1];
    const count = Math.ceil(maxHours / step - 1e-9);
    return {
      top: count * step,
      ticks: Array.from({ length: count }, (_, index) => (index + 1) * step),
    };
  });

  const label = $derived(
    offset === 0 ? 'Cette semaine' : offset === 1 ? 'Semaine dernière' : `Il y a ${offset} semaines`,
  );

  /** 1.5 → "1h30", 2 → "2h", 0.25 → "15m" */
  function hoursLabel(hours: number): string {
    const minutes = Math.round(hours * 60);
    const h = Math.floor(minutes / 60);
    const m = minutes % 60;
    if (h === 0) return `${m}m`;
    return m === 0 ? `${h}h` : `${h}h${String(m).padStart(2, '0')}`;
  }

  function percent(hours: number): string {
    return `${(hours / axis.top) * 100}%`;
  }

  // Charge les jours de la semaine affichée (à l'ouverture, en changeant de semaine, et après minuit).
  $effect(() => {
    const week = days;
    untrack(() => load(week));
  });

  async function load(week: string[]) {
    const id = ++request;
    const now = dayKey(new Date());
    try {
      const loaded = await Promise.all(
        week.filter((day) => day <= now).map((day) => api.getDayDetail(day)),
      );
      if (id !== request) return; // une autre semaine a été demandée entre-temps
      details = new Map(loaded.map((detail) => [detail.day, detail]));
    } catch (error) {
      tracker.error = String(error);
    }
  }

  /** Le détail des tâches d'aujourd'hui change en direct : on le redemande au survol. */
  async function refreshToday() {
    try {
      const detail = await api.getDayDetail(today);
      details = new Map(details).set(detail.day, detail);
    } catch (error) {
      tracker.error = String(error);
    }
  }

  function go(next: number) {
    hovered = null;
    offset = Math.max(0, next);
  }

  function show(day: string, column: HTMLElement) {
    if (!root || day > today) return;
    const box = root.getBoundingClientRect();
    const rect = column.getBoundingClientRect();
    hovered = {
      day,
      x: rect.left - box.left + rect.width / 2,
      y: rect.top - box.top - 6,
    };
    if (day === today) refreshToday();
  }

  function hide() {
    hovered = null;
  }

  const hoveredDetail = $derived.by((): DayDetail | null => {
    if (!hovered) return null;
    const { day } = hovered;
    const detail = details.get(day) ?? { day, totalMs: 0, tasks: [] };
    return day === today ? { ...detail, totalMs: tracker.mainMs } : detail;
  });
</script>

<section class="week" bind:this={root} aria-label="Heures par jour">
  <header>
    <div class="nav">
      <button
        class="arrow"
        onclick={() => go(offset + 1)}
        disabled={start <= firstMonday}
        title="Semaine précédente"
        aria-label="Semaine précédente"
      >
        <Icon name="chevron-left" size={15} />
      </button>
      <button
        class="arrow"
        onclick={() => go(offset - 1)}
        disabled={offset === 0}
        title="Semaine suivante"
        aria-label="Semaine suivante"
      >
        <Icon name="chevron-right" size={15} />
      </button>
      {#if offset === 0}
        <span class="label">{label}</span>
      {:else}
        <button class="label back" onclick={() => go(0)} title="Revenir à cette semaine">{label}</button>
      {/if}
      <span class="muted">{formatWeek(start, days[6], currentYear)}</span>
    </div>
    <p class="summary">
      <strong>{formatHm(weekMs)}</strong>
      <span class="muted">· {studiedDays} {studiedDays > 1 ? 'jours' : 'jour'}</span>
    </p>
  </header>

  <div class="chart">
    <div class="ticks" aria-hidden="true">
      <span style:bottom="0%">0</span>
      {#each axis.ticks as tick (tick)}
        <span style:bottom={percent(tick)}>{hoursLabel(tick)}</span>
      {/each}
    </div>

    <div class="plot">
      <div class="gridlines" aria-hidden="true">
        {#each axis.ticks as tick (tick)}
          <i style:bottom={percent(tick)}></i>
        {/each}
        <i class="baseline"></i>
      </div>

      <div class="columns">
        {#each days as day, index (day)}
          {@const ms = totals[index]}
          <button
            class="column"
            class:today={day === today}
            disabled={day > today}
            aria-label="{formatShortDay(day)} : {ms > 0 ? formatHm(ms) : 'rien'}"
            onmouseenter={(event) => show(day, event.currentTarget)}
            onmouseleave={hide}
            onfocus={(event) => show(day, event.currentTarget)}
            onblur={hide}
          >
            <span class="slot">
              <span class="bar" class:filled={ms > 0} style:height={percent(ms / HOUR_MS)}></span>
            </span>
            <span class="day">{WEEKDAYS[index]} {dateFromKey(day).getDate()}</span>
          </button>
        {/each}
      </div>
    </div>
  </div>

  {#if hovered && hoveredDetail}
    <DayPopover
      title={formatLongDay(hoveredDetail.day)}
      totalMs={hoveredDetail.totalMs}
      tasks={hoveredDetail.tasks}
      x={hovered.x}
      y={hovered.y}
      below={false}
      containerWidth={root?.clientWidth ?? 0}
    />
  {/if}
</section>

<style>
  .week {
    --plot-h: 180px;
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
  }

  .nav {
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
    font-size: 13px;
    white-space: nowrap;
  }

  .arrow {
    width: 26px;
    height: 26px;
    flex: none;
    border-radius: 7px;
    display: grid;
    place-items: center;
    color: var(--muted);
  }

  .arrow:not(:disabled):hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .label {
    margin: 0 6px 0 4px;
    font-weight: 600;
  }

  .back {
    padding: 2px 6px;
    margin: 0 2px 0 -2px;
    border-radius: 6px;
  }

  .back:hover {
    background: var(--surface-2);
  }

  .muted {
    color: var(--muted);
  }

  .summary {
    margin: 0;
    font-size: 13px;
    white-space: nowrap;
  }

  .summary strong {
    font: 700 14px var(--font-digits);
  }

  .chart {
    display: flex;
    gap: 8px;
  }

  /* Graduations à gauche, alignées sur les lignes de la grille */
  .ticks {
    position: relative;
    flex: none;
    width: 30px;
    height: var(--plot-h);
    font: 500 10px/1 var(--font-digits);
    color: var(--muted);
  }

  .ticks span {
    position: absolute;
    right: 0;
    transform: translateY(50%);
  }

  .plot {
    position: relative;
    flex: 1;
    min-width: 0;
  }

  .gridlines {
    position: absolute;
    inset: 0 0 auto;
    height: var(--plot-h);
    pointer-events: none;
  }

  .gridlines i {
    position: absolute;
    left: 0;
    right: 0;
    height: 1px;
    background: color-mix(in srgb, var(--line) 60%, transparent);
  }

  .gridlines i.baseline {
    bottom: 0;
    background: var(--line);
  }

  .columns {
    position: relative;
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
  }

  /* Toute la colonne réagit au survol, pas seulement la barre */
  .column {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 7px;
    min-width: 0;
  }

  .column:disabled {
    opacity: 0.45;
  }

  .slot {
    width: calc(100% - 6px);
    height: var(--plot-h);
    display: flex;
    align-items: flex-end;
    justify-content: center;
    border-radius: 6px 6px 0 0;
  }

  .column:not(:disabled):hover .slot,
  .column:focus-visible .slot {
    background: var(--surface-2);
  }

  /* Au clavier, le contour est sur la zone de la barre plutôt que sur toute la colonne */
  .column:focus-visible {
    outline: none;
  }

  .column:focus-visible .slot {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .bar {
    width: 24px;
    max-width: 70%;
    border-radius: 4px 4px 0 0;
    background: var(--heat-max);
    transition: height 0.3s ease;
  }

  /* Une petite journée reste visible */
  .bar.filled {
    min-height: 3px;
  }

  .day {
    font: 500 10.5px/1 var(--font-digits);
    color: var(--muted);
    white-space: nowrap;
  }

  .column.today .day {
    font-weight: 700;
    color: var(--text);
  }
</style>
