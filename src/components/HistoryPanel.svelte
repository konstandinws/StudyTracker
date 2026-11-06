<script lang="ts">
  import { api } from '../lib/api';
  import { dayKey, formatHm } from '../lib/format';
  import { tracker } from '../lib/tracker.svelte';
  import type { DayDetail } from '../lib/types';
  import DayPopover from './DayPopover.svelte';
  import Heatmap from './Heatmap.svelte';

  let container = $state<HTMLElement>();
  let selected = $state<{ detail: DayDetail; x: number; y: number; below: boolean } | null>(null);

  /** L'historique (aujourd'hui compris) se rafraîchit toutes les heures. */
  const REFRESH_EVERY_MS = 60 * 60 * 1000;

  // Charge l'historique à l'ouverture de l'onglet, et à chaque changement de jour.
  const dayStart = $derived(tracker.snap?.dayStart);
  $effect(() => {
    void dayStart;
    tracker.loadHistory();
  });

  // …puis toutes les heures tant que l'onglet est ouvert.
  $effect(() => {
    const timer = setInterval(() => tracker.loadHistory(), REFRESH_EVERY_MS);
    return () => clearInterval(timer);
  });

  const today = $derived(dayKey(new Date(tracker.now)));

  const values = $derived.by(() => {
    const map = new Map<string, number>();
    for (const day of tracker.history) map.set(day.day, day.totalMs);
    return map;
  });

  const totalMs = $derived([...values.values()].reduce((sum, ms) => sum + ms, 0));
  const studiedDays = $derived([...values.values()].filter((ms) => ms >= 60_000).length);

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
  <p class="summary">
    <strong>{formatHm(totalMs)}</strong> d'étude sur les 12 derniers mois
    <span class="muted">· {studiedDays} {studiedDays > 1 ? 'jours' : 'jour'}</span>
  </p>

  <div class="card">
    <Heatmap {values} {today} onselect={openDay} onscroll={close} />
  </div>

  <p class="hint">Clique sur un jour pour voir le détail de ses tâches.</p>

  {#if selected}
    <div class="popover-host">
      <DayPopover
        detail={selected.detail}
        x={selected.x}
        y={selected.y}
        below={selected.below}
        containerWidth={container?.clientWidth ?? 0}
        onclose={close}
      />
    </div>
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

  .card {
    padding: 12px 12px 8px;
    border-radius: var(--radius);
    border: 1px solid var(--line);
    background: var(--surface);
  }

  .hint {
    margin: 0;
    font-size: 12px;
    color: var(--muted);
  }
</style>
