<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { tracker } from '../lib/tracker.svelte';
  import { formatClock } from '../lib/format';
  import Icon from './Icon.svelte';
  import Marquee from './Marquee.svelte';

  const current = $derived(tracker.currentTask);

  // Toute la surface sert à déplacer la fenêtre (elle n'a plus de barre de titre).
  // Double-clic : retour à la grande fenêtre.
  function onMouseDown(event: MouseEvent) {
    if (event.button !== 0) return;
    if ((event.target as HTMLElement).closest('button')) return;
    if (event.detail >= 2) {
      tracker.setMini(false);
      return;
    }
    getCurrentWindow()
      .startDragging()
      .catch(() => {});
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="mini"
  class:live={tracker.running}
  onmousedown={onMouseDown}
  ondblclick={() => tracker.setMini(false)}
>
  <div class="row">
    <span class="clock">{formatClock(tracker.mainMs)}</span>
    <div class="play-slot">
      <button
        class="play"
        onclick={tracker.toggleMain}
        title={tracker.running ? 'Pause' : 'Reprendre'}
        aria-label={tracker.running ? 'Pause' : 'Reprendre'}
      >
        <Icon name={tracker.running ? 'pause' : 'play'} size={17} />
      </button>
    </div>
    <button
      class="expand"
      onclick={() => tracker.setMini(false)}
      title="Agrandir"
      aria-label="Revenir à la grande fenêtre"
    >
      <Icon name="expand" size={14} />
    </button>
  </div>
  <div class="row task">
    {#if current}
      <span class="title"><Marquee text={current.title} /></span>
      <span class="time">{formatClock(tracker.taskMs(current))}</span>
    {:else}
      <span class="title none">Aucune tâche en cours</span>
    {/if}
  </div>
</div>

<style>
  .mini {
    position: relative;
    height: 100%;
    display: grid;
    align-content: center;
    gap: 6px;
    padding: 10px 10px 10px 16px;
    cursor: default;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .clock {
    font: 700 30px/1 var(--font-digits);
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
    color: var(--muted);
  }

  .live .clock {
    color: var(--text);
  }

  /* Tout l'espace à droite du chrono ; le bouton y est centré. */
  .play-slot {
    flex: 1;
    display: flex;
    justify-content: center;
  }

  .play {
    width: 38px;
    height: 38px;
    flex: none;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: var(--accent-ink);
  }

  .play:hover {
    opacity: 0.85;
  }

  /* Dans le coin, hors du flux : ne décale pas le bouton play/pause. */
  .expand {
    position: absolute;
    top: 3px;
    right: 3px;
    width: 22px;
    height: 22px;
    border-radius: 7px;
    display: grid;
    place-items: center;
    opacity: 0;
    transition: opacity 0.15s;
  }

  .mini:hover .expand,
  .expand:focus-visible {
    opacity: 1;
  }

  .expand:hover {
    background: var(--surface-2);
  }

  .task {
    font-size: 13px;
    padding-right: 6px;
  }

  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .title.none {
    color: var(--muted);
  }

  .time {
    font: 600 12.5px var(--font-digits);
    font-variant-numeric: tabular-nums;
    color: var(--muted);
  }

  .live .time {
    color: var(--live);
  }
</style>
