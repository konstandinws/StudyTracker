<script lang="ts">
  // Onglet Playlist : le lecteur (miniature, temps, barre, commandes), l'ajout d'un
  // lien YouTube, puis la liste. Cliquer une vidéo la lance.
  import { formatMedia } from '../lib/format';
  import { player } from '../lib/player.svelte';
  import { thumbnailUrl } from '../lib/youtube';
  import Icon from './Icon.svelte';
  import VolumeSlider from './VolumeSlider.svelte';

  const SKIP_MS = 5000; // flèches ← → sur la barre

  let link = $state('');
  /** Miniatures introuvables : on affiche l'icône à la place. */
  let brokenThumbs = $state<Record<string, boolean>>({});

  /** Vidéo affichée : celle en cours, sinon la première de la liste. */
  const shown = $derived(player.current ?? player.tracks[0] ?? null);
  const progress = $derived(
    player.durationMs > 0 ? Math.min(1, player.timeMs / player.durationMs) : 0,
  );
  const label = $derived.by(() => {
    if (!shown) return 'Playlist vide';
    if (player.status === 'loading') return 'Chargement…';
    if (player.status === 'playing') return 'En cours';
    if (player.status === 'paused') return 'En pause';
    return player.current ? 'Prêt' : 'À suivre';
  });
  const playLabel = $derived(player.playing ? 'Pause' : 'Lecture');
  const volumeIcon = $derived(
    player.volume === 0 ? 'volume-off' : player.volume < 50 ? 'volume-low' : 'volume',
  );

  async function add(event: SubmitEvent) {
    event.preventDefault();
    if (await player.add(link)) link = '';
  }

  function seekAt(event: PointerEvent) {
    if (event.button !== 0) return;
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    player.seek((event.clientX - box.left) / box.width);
  }

  function onBarKey(event: KeyboardEvent) {
    if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
      event.preventDefault();
      player.skipBy(event.key === 'ArrowLeft' ? -SKIP_MS : SKIP_MS);
    }
  }

  /** Clic sur une vidéo de la liste : la lance (ou met en pause / reprend si c'est celle en cours). */
  function choose(id: number) {
    if (id === player.currentId && player.status !== 'idle') player.toggle();
    else player.playTrack(id);
  }

  function thumbBroken(videoId: string) {
    brokenThumbs[videoId] = true;
  }
</script>

<div class="playlist">
  <section class="player" class:live={player.status === 'playing'} aria-label="Lecteur">
    <div class="top">
      <div class="art">
        <Icon name="music" size={26} />
        {#if shown && !brokenThumbs[shown.videoId]}
          <img src={thumbnailUrl(shown.videoId)} alt="" onerror={() => thumbBroken(shown.videoId)} />
        {/if}
      </div>
      <div class="info">
        <span class="label" class:on={player.status === 'playing'}>{label}</span>
        <span class="title">{shown?.title ?? 'Aucune vidéo'}</span>
        <span class="author">{shown ? shown.author : 'Colle un lien YouTube ci-dessous.'}</span>
        {#if player.error}
          <span class="error" role="alert">{player.error}</span>
        {/if}
      </div>
    </div>

    {#if player.live}
      <div class="live-badge"><span class="dot"></span> En direct</div>
    {:else}
      <div
        class="bar"
        class:ready={player.durationMs > 0 && player.status !== 'idle'}
        role="slider"
        tabindex="0"
        aria-label="Position dans la vidéo"
        aria-valuemin={0}
        aria-valuemax={Math.round(player.durationMs / 1000)}
        aria-valuenow={Math.round(player.timeMs / 1000)}
        aria-valuetext={formatMedia(player.timeMs)}
        onpointerdown={seekAt}
        onkeydown={onBarKey}
      >
        <span class="fill" style:width="{progress * 100}%"></span>
      </div>
      <div class="times">
        <span>{formatMedia(player.timeMs)}</span>
        <span>{player.durationMs > 0 ? formatMedia(player.durationMs) : '--:--'}</span>
      </div>
    {/if}

    <div class="controls">
      <span></span>
      <div class="buttons">
        <button
          class="skip"
          onclick={player.previous}
          disabled={player.tracks.length === 0}
          title="Précédente"
          aria-label="Vidéo précédente"
        >
          <Icon name="skip-back" size={18} />
        </button>
        <button
          class="play"
          onclick={player.toggle}
          disabled={player.tracks.length === 0}
          title={playLabel}
          aria-label={playLabel}
        >
          <Icon name={player.playing ? 'pause' : 'play'} size={22} />
        </button>
        <button
          class="skip"
          onclick={player.next}
          disabled={player.tracks.length === 0}
          title="Suivante"
          aria-label="Vidéo suivante"
        >
          <Icon name="skip-forward" size={18} />
        </button>
      </div>
      <div class="volume" onwheel={player.wheelVolume}>
        <button
          class="mute"
          onclick={player.toggleMute}
          title={player.volume === 0 ? 'Remettre le son' : 'Couper le son'}
          aria-label={player.volume === 0 ? 'Remettre le son' : 'Couper le son'}
        >
          <Icon name={volumeIcon} size={18} />
        </button>
        <VolumeSlider />
      </div>
    </div>
  </section>

  <form class="add" onsubmit={add}>
    <input
      bind:value={link}
      oninput={() => (player.addError = null)}
      placeholder={player.adding ? 'Ajout…' : '+ Coller un lien YouTube, puis Entrée'}
      disabled={player.adding}
      autocomplete="off"
      spellcheck="false"
      aria-label="Lien d'une vidéo YouTube"
    />
  </form>
  {#if player.addError}
    <p class="add-error" role="alert">{player.addError}</p>
  {/if}

  <h2 class="label">Playlist{player.tracks.length > 0 ? ` · ${player.tracks.length}` : ''}</h2>
  {#if player.tracks.length > 0}
    <ul class="list">
      {#each player.tracks as track (track.id)}
        {@const isCurrent = track.id === player.currentId}
        <li class="track" class:current={isCurrent} class:live={isCurrent && player.playing}>
          <button class="row" onclick={() => choose(track.id)} title="Lire « {track.title} »">
            <span class="thumb">
              <Icon name="music" size={14} />
              {#if !brokenThumbs[track.videoId]}
                <img
                  src={thumbnailUrl(track.videoId)}
                  alt=""
                  loading="lazy"
                  onerror={() => thumbBroken(track.videoId)}
                />
              {/if}
            </span>
            <span class="text">
              <span class="track-title">{track.title}</span>
              <span class="track-author">{track.author}</span>
            </span>
            <span class="duration">
              {track.durationMs !== null ? formatMedia(track.durationMs) : ''}
            </span>
          </button>
          <button
            class="delete"
            onclick={() => player.remove(track.id)}
            title="Retirer de la playlist"
            aria-label="Retirer « {track.title} » de la playlist"
          >
            <Icon name="close" size={13} />
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="empty">
      Colle le lien d'une vidéo YouTube (youtube.com/watch?v=…, youtu.be/…) : elle s'ajoute ici.
    </p>
  {/if}
</div>

<style>
  .playlist {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .label {
    margin: 0;
    font: 500 11px/1.2 var(--font-digits);
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--muted);
  }

  /* ---------- Lecteur ---------- */

  .player {
    display: grid;
    gap: 10px;
    padding: 14px;
    border-radius: var(--radius);
    border: 1px solid var(--line);
    background: var(--surface);
  }

  .player.live {
    border-color: var(--live);
  }

  .top {
    display: grid;
    grid-template-columns: 160px minmax(0, 1fr);
    gap: 14px;
    align-items: start;
  }

  .art,
  .thumb {
    position: relative;
    display: grid;
    place-items: center;
    overflow: hidden;
    aspect-ratio: 16 / 9;
    border-radius: 8px;
    background: var(--surface-2);
    color: var(--muted);
  }

  .art img,
  .thumb img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .info {
    min-width: 0;
    display: grid;
    gap: 4px;
    align-content: start;
  }

  .label.on {
    color: var(--live);
  }

  .title {
    font-weight: 600;
    line-height: 1.3;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }

  .author {
    font-size: 12.5px;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .error {
    font-size: 12px;
    color: var(--danger);
  }

  .bar {
    position: relative;
    height: 6px;
    border-radius: 3px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .bar.ready {
    cursor: pointer;
  }

  .bar:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 3px;
  }

  .fill {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: 3px;
    background: var(--accent);
    /* le temps est relu 4 fois par seconde : la barre avance en continu entre deux lectures */
    transition: width 0.25s linear;
  }

  .player.live .fill {
    background: var(--live);
  }

  .times {
    display: flex;
    justify-content: space-between;
    margin-top: -4px;
    font: 500 12px var(--font-digits);
    font-variant-numeric: tabular-nums;
    color: var(--muted);
  }

  .live-badge {
    display: flex;
    align-items: center;
    gap: 7px;
    font: 600 11px var(--font-digits);
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--danger);
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--danger);
  }

  /* Commandes au centre, volume à droite. */
  .controls {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 12px;
  }

  .buttons {
    display: flex;
    align-items: center;
    gap: 18px;
  }

  .volume {
    justify-self: end;
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .mute {
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    color: var(--muted);
  }

  .mute:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .skip {
    width: 36px;
    height: 36px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    color: var(--muted);
  }

  .skip:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
  }

  .play {
    width: 46px;
    height: 46px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--accent);
    color: var(--accent-ink);
  }

  .play:hover:not(:disabled) {
    opacity: 0.85;
  }

  /* ---------- Ajout ---------- */

  .add input {
    width: 100%;
    background: var(--surface);
    border: 1px dashed var(--line);
    border-radius: 10px;
    padding: 9px 12px;
  }

  .add input::placeholder {
    color: var(--muted);
  }

  .add input:focus {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
    border-style: solid;
  }

  .add-error {
    margin: -4px 0 0;
    font-size: 12.5px;
    color: var(--danger);
  }

  /* ---------- Liste ---------- */

  .list {
    list-style: none;
    margin: 0;
    padding: 0 2px 0 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-x: hidden;
    overflow-y: auto;
    min-height: 0;
  }

  .track {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 28px;
    align-items: center;
    gap: 4px;
    padding-right: 6px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid transparent;
  }

  .track.current {
    border-color: var(--line);
  }

  .track.live {
    border-color: var(--live);
  }

  .row {
    min-width: 0;
    display: grid;
    grid-template-columns: 64px minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    padding: 6px 4px 6px 6px;
    text-align: left;
  }

  .text {
    min-width: 0;
    display: grid;
  }

  .track-title,
  .track-author {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .track-title {
    font-size: 13.5px;
  }

  .live .track-title {
    color: var(--live);
  }

  .track-author {
    font-size: 12px;
    color: var(--muted);
  }

  .duration {
    font: 500 12px var(--font-digits);
    font-variant-numeric: tabular-nums;
    color: var(--muted);
  }

  .delete {
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    color: var(--muted);
    opacity: 0;
  }

  .track:hover .delete,
  .delete:focus-visible {
    opacity: 1;
  }

  .delete:hover {
    color: var(--danger);
  }

  .empty {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }
</style>
