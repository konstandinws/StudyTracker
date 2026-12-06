<script lang="ts">
  // Grille façon GitHub : une colonne par semaine (lundi → dimanche),
  // du jour `from` au jour `to`.
  // Couleur : dégradé entre le jour le plus léger (vert clair) et le record (vert foncé).
  import { dateFromKey, dayKey, formatHm, formatShortDay } from '../lib/format';

  let {
    values,
    today,
    from,
    to,
    onselect,
    onscroll,
  }: {
    /** Temps d'étude par jour ("2026-11-06" → ms). */
    values: Map<string, number>;
    /** Jour d'aujourd'hui ("2026-11-06"). */
    today: string;
    /** Premier et dernier jour affichés, inclus. */
    from: string;
    to: string;
    onselect: (day: string, cell: HTMLElement) => void;
    onscroll?: () => void;
  } = $props();

  const MIN_MS = 60_000; // en dessous d'une minute, le jour compte comme vide
  const MONTHS = ['janv.', 'févr.', 'mars', 'avr.', 'mai', 'juin', 'juil.', 'août', 'sept.', 'oct.', 'nov.', 'déc.'];

  let root = $state<HTMLElement>();
  let scroller = $state<HTMLElement>();
  let tip = $state<{ text: string; x: number; y: number } | null>(null);

  /** Cases de la grille, depuis le lundi de la semaine de `from` ; les jours
   *  avant `from` gardent leur place mais ne sont pas affichés. */
  const days = $derived.by(() => {
    const start = dateFromKey(from);
    const end = dateFromKey(to);
    const gridStart = new Date(start);
    gridStart.setDate(start.getDate() - ((start.getDay() + 6) % 7)); // lundi = 0
    const list: { key: string; shown: boolean }[] = [];
    for (const d = new Date(gridStart); d <= end; d.setDate(d.getDate() + 1)) {
      const key = dayKey(d);
      list.push({ key, shown: key >= from });
    }
    return list;
  });

  const weeks = $derived(Math.ceil(days.length / 7));

  /** Jour le plus léger et record parmi les jours affichés. */
  const scale = $derived.by(() => {
    let min = Infinity;
    let max = 0;
    for (const { key, shown } of days) {
      if (!shown) continue;
      const ms = values.get(key) ?? 0;
      if (ms < MIN_MS) continue;
      min = Math.min(min, ms);
      max = Math.max(max, ms);
    }
    return { min, max };
  });

  /** Intensité de 0 à 100 %, ou null pour un jour vide. */
  function level(ms: number): number | null {
    if (ms < MIN_MS) return null;
    const { min, max } = scale;
    if (max <= min) return 100;
    return Math.round(((ms - min) / (max - min)) * 100);
  }

  const monthLabels = $derived.by(() => {
    const labels: { column: number; text: string }[] = [];
    let lastMonth = -1;
    let lastColumn = -10;
    for (let week = 0; week < weeks; week++) {
      // premier jour affiché de la colonne
      const first = days.slice(week * 7, week * 7 + 7).find((day) => day.shown);
      if (!first) continue;
      const date = dateFromKey(first.key);
      const month = date.getMonth();
      if (month === lastMonth) continue;
      lastMonth = month;
      // pas d'étiquette coupée sur la première colonne, ni sur la dernière (elle dépasserait
      // à droite de la grille et la ferait défiler), ni deux étiquettes collées
      if ((week > 0 || date.getDate() <= 7) && week < weeks - 1 && week - lastColumn >= 3) {
        labels.push({ column: week + 1, text: MONTHS[month] });
        lastColumn = week;
      }
    }
    return labels;
  });

  function describe(key: string): string {
    const ms = values.get(key) ?? 0;
    return `${ms >= MIN_MS ? formatHm(ms) : 'Rien'} · ${formatShortDay(key)}`;
  }

  function showTip(key: string, cell: HTMLElement) {
    if (!root) return;
    const box = root.getBoundingClientRect();
    const rect = cell.getBoundingClientRect();
    const x = rect.left - box.left + rect.width / 2;
    tip = {
      text: describe(key),
      x: Math.max(60, Math.min(box.width - 60, x)),
      y: rect.top - box.top - 6,
    };
  }

  function select(key: string, cell: HTMLElement) {
    tip = null;
    onselect(key, cell);
  }

  // À l'ouverture et à chaque changement de période, on montre la fin (le plus récent).
  $effect(() => {
    void days;
    if (scroller) scroller.scrollLeft = scroller.scrollWidth;
  });
</script>

<div class="root" bind:this={root}>
  <div class="frame">
    <!-- Les jours restent fixes à gauche pendant que les semaines défilent -->
    <div class="weekdays" aria-hidden="true">
      <span>lun.</span><span></span><span>mer.</span><span></span><span>ven.</span><span></span><span></span>
    </div>
    <div
      class="scroll"
      bind:this={scroller}
      onscroll={() => {
        tip = null;
        onscroll?.();
      }}
    >
      <div class="weeks">
        <div
          class="months"
          aria-hidden="true"
          style:grid-template-columns="repeat({weeks}, 11px)"
        >
          {#each monthLabels as label (label.column)}
            <span style:grid-column={label.column}>{label.text}</span>
          {/each}
        </div>
        <div class="grid">
          {#each days as { key, shown } (key)}
            {@const lvl = level(values.get(key) ?? 0)}
            {#if !shown}
              <span class="cell outside"></span>
            {:else}
            <button
              class="cell"
              class:empty={lvl === null}
              class:today={key === today}
              style:--p={lvl === null ? null : `${lvl}%`}
              data-day={key}
              aria-label={describe(key)}
              onclick={(event) => select(key, event.currentTarget)}
              onmouseenter={(event) => showTip(key, event.currentTarget)}
              onmouseleave={() => (tip = null)}
            ></button>
            {/if}
          {/each}
        </div>
      </div>
    </div>
  </div>

  <div class="legend" aria-hidden="true">
    <span>Moins</span>
    <i class="swatch empty"></i>
    <i class="swatch" style:--p="0%"></i>
    <i class="swatch" style:--p="33%"></i>
    <i class="swatch" style:--p="66%"></i>
    <i class="swatch" style:--p="100%"></i>
    <span>Plus</span>
  </div>

  {#if tip}
    <div class="tip" style:left="{tip.x}px" style:top="{tip.y}px">{tip.text}</div>
  {/if}
</div>

<style>
  .root {
    position: relative;
    display: grid;
    /* la grille ne doit jamais élargir la carte : elle défile à l'intérieur */
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
  }

  .frame {
    display: flex;
    gap: 6px;
    min-width: 0;
  }

  .scroll {
    flex: 1;
    min-width: 0;
    overflow-x: auto;
    padding-bottom: 6px;
  }

  .weeks {
    width: max-content;
    /* place pour le contour de la case survolée / d'aujourd'hui */
    padding: 0 3px 0 2px;
  }

  .weekdays {
    display: grid;
    grid-template-rows: repeat(7, 11px);
    gap: 3px;
    margin-top: 18px;
    font: 500 9.5px/11px var(--font-digits);
    color: var(--muted);
  }

  .months {
    display: grid;
    gap: 3px;
    height: 15px;
    margin-bottom: 3px;
    font: 500 9.5px/15px var(--font-digits);
    color: var(--muted);
  }

  .months span {
    white-space: nowrap;
  }

  .grid {
    display: grid;
    grid-template-rows: repeat(7, 11px);
    grid-auto-flow: column;
    grid-auto-columns: 11px;
    gap: 3px;
  }

  .cell,
  .swatch {
    width: 11px;
    height: 11px;
    border-radius: 2.5px;
    background: color-mix(in oklch, var(--heat-max) var(--p, 0%), var(--heat-min));
  }

  .cell.empty,
  .swatch.empty {
    background: var(--heat-0);
  }

  /* Jours avant le début de la période : la place reste, la case est invisible */
  .cell.outside {
    visibility: hidden;
  }

  .cell.today {
    outline: 1px solid var(--muted);
    outline-offset: 1px;
  }

  .cell:hover {
    outline: 1.5px solid var(--text);
    outline-offset: 1px;
  }

  .legend {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 3px;
    font-size: 11px;
    color: var(--muted);
  }

  .legend span {
    margin: 0 4px;
  }

  .swatch {
    display: block;
  }

  .tip {
    position: absolute;
    z-index: 5;
    transform: translate(-50%, -100%);
    pointer-events: none;
    white-space: nowrap;
    padding: 5px 9px;
    border-radius: 6px;
    font-size: 12px;
    font-weight: 600;
    background: var(--text);
    color: var(--bg);
  }
</style>
