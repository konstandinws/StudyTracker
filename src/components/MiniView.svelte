<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { api } from '../lib/api';
  import { player } from '../lib/player.svelte';
  import { tracker } from '../lib/tracker.svelte';
  import { formatClock, formatMedia } from '../lib/format';
  import { thumbnailOf } from '../lib/music';
  import Icon from './Icon.svelte';
  import Marquee from './Marquee.svelte';
  import VolumeSlider from './VolumeSlider.svelte';

  const current = $derived(tracker.currentTask);

  // ---------- Musique (sous le chrono, si la playlist n'est pas vide) ----------
  /** Son montré : celui en cours, sinon le premier de la liste choisie dans l'onglet Playlist. */
  const track = $derived(player.shown);
  const hasMusic = $derived(track !== null);
  const progress = $derived(
    player.durationMs > 0 ? Math.min(1, player.timeMs / player.durationMs) : 0,
  );
  let brokenThumb = $state<string | null>(null);
  const thumb = $derived(track && brokenThumb !== track.uri ? thumbnailOf(track) : null);

  // La fenêtre mini grandit (ou rétrécit) quand la musique apparaît (ou disparaît).
  $effect(() => {
    api.setMiniMusic(hasMusic).catch(() => {});
  });

  /** Boutons et curseurs gardent leurs clics (ni déplacement, ni retour à la grande fenêtre). */
  const isControl = (event: MouseEvent) =>
    (event.target as HTMLElement).closest('button, input') !== null;

  // Toute la surface sert à déplacer la fenêtre (elle n'a plus de barre de titre).
  // Double-clic : retour à la grande fenêtre.
  function onMouseDown(event: MouseEvent) {
    if (event.button !== 0) return;
    if (isControl(event)) return;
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
  ondblclick={(event) => {
    if (!isControl(event)) tracker.setMini(false);
  }}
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

  {#if hasMusic && track}
    <div class="music" class:on={player.status === 'playing'}>
      <span class="thumb">
        <Icon name="music" size={13} />
        {#if thumb}
          <img src={thumb} alt="" onerror={() => (brokenThumb = track.uri)} />
        {/if}
      </span>
      <div class="music-main">
        <span class="music-title"><Marquee text={track.title} /></span>
        <div class="music-controls">
          <button onclick={player.previous} title="Précédent" aria-label="Son précédent">
            <Icon name="skip-back" size={13} />
          </button>
          <button
            class="music-play"
            onclick={player.toggle}
            title={player.playing ? 'Pause' : 'Lecture'}
            aria-label={player.playing ? 'Mettre la musique en pause' : 'Lancer la musique'}
          >
            <Icon name={player.playing ? 'pause' : 'play'} size={12} />
          </button>
          <button onclick={player.next} title="Suivant" aria-label="Son suivant">
            <Icon name="skip-forward" size={13} />
          </button>
          <!-- Volume : au survol (ou au clavier), le curseur prend la place du temps ; molette aussi. -->
          <div class="vol" class:off={!player.canSetVolume} onwheel={player.wheelVolume}>
            <span class="music-time">
              {#if player.live}En direct{:else}{formatMedia(player.timeMs)}{/if}
            </span>
            <span class="vol-slider"><VolumeSlider width={46} /></span>
            <button
              onclick={player.toggleMute}
              disabled={!player.canSetVolume}
              title={!player.canSetVolume
                ? 'Spotify : règle le volume dans Windows'
                : player.volume === 0
                  ? 'Remettre le son'
                  : `Volume : ${player.volume} %`}
              aria-label={player.volume === 0 ? 'Remettre le son' : 'Couper le son'}
            >
              <Icon name={player.volume === 0 ? 'volume-off' : player.volume < 50 ? 'volume-low' : 'volume'} size={14} />
            </button>
          </div>
        </div>
      </div>
    </div>
    {#if !player.live}
      <div class="music-bar" aria-hidden="true">
        <span style:width="{progress * 100}%"></span>
      </div>
    {/if}
  {/if}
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

  /* ---------- Musique ---------- */

  .music {
    display: grid;
    grid-template-columns: 64px minmax(0, 1fr);
    align-items: center;
    gap: 10px;
    padding: 6px 6px 0 0;
    border-top: 1px solid var(--line);
  }

  .thumb {
    position: relative;
    display: grid;
    place-items: center;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: 5px;
    background: var(--surface-2);
    color: var(--muted);
  }

  .thumb img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .music-main {
    min-width: 0;
    display: grid;
    gap: 1px;
  }

  .music-title {
    min-width: 0;
    font-size: 12px;
    color: var(--muted);
  }

  .music.on .music-title {
    color: var(--text);
  }

  .music-controls {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .music-controls button {
    width: 22px;
    height: 22px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 50%;
    color: var(--muted);
  }

  .music-controls button:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .music-controls .music-play {
    color: var(--text);
    background: var(--surface-2);
  }

  .vol {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 2px;
  }

  .music-time {
    flex: 1;
    padding-left: 4px;
    font: 500 11px var(--font-digits);
    font-variant-numeric: tabular-nums;
    color: var(--muted);
    white-space: nowrap;
  }

  /* Spotify : le volume ne se règle pas depuis l'app. */
  .vol.off button {
    opacity: 0.45;
  }

  .vol-slider {
    display: none;
    flex: 1;
    justify-content: flex-end;
    padding-left: 4px;
  }

  .vol:hover .music-time,
  .vol:focus-within .music-time {
    display: none;
  }

  .vol:hover .vol-slider,
  .vol:focus-within .vol-slider {
    display: flex;
  }

  .music-bar {
    height: 3px;
    margin-right: 6px;
    border-radius: 2px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .music-bar span {
    display: block;
    height: 100%;
    background: var(--muted);
    transition: width 0.25s linear;
  }

  .music.on + .music-bar span {
    background: var(--live);
  }
</style>
