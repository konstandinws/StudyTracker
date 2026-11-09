<script lang="ts">
  // Onglet Playlist : le lecteur (miniature, temps, barre, commandes, volume), le choix
  // de la liste (« Mes sons » ou une playlist), le champ d'ajout, puis les sons de la liste.
  // Cliquer un son le lance ; sa poignée le déplace.
  // Le champ d'ajout prend un lien YouTube ou Spotify, ou un titre : il est alors cherché
  // sur YouTube, et les résultats remplacent la liste. Cliquer un résultat l'ajoute à la
  // liste et le lance (au clavier : ↑ ↓ pour choisir, Entrée pour lancer, Échap pour fermer).
  import { onDestroy, tick } from 'svelte';
  import { move } from '../lib/animate';
  import { formatMedia } from '../lib/format';
  import { looksLikeLink, subtitleOf, thumbnailOf } from '../lib/music';
  import { player, type ListId } from '../lib/player.svelte';
  import type { SearchResult } from '../lib/types';
  import { NOT_EMBEDDABLE, thumbnailUrl } from '../lib/youtube';
  import Icon from './Icon.svelte';
  import PlaylistPicker from './PlaylistPicker.svelte';
  import VolumeSlider from './VolumeSlider.svelte';

  const SKIP_MS = 5000; // flèches ← → sur la barre

  /** Texte du champ d'ajout : un lien, ou un titre à chercher. */
  let entry = $state('');
  let entryEl = $state<HTMLInputElement>();
  /** Images introuvables (par URI de son) : on affiche l'icône à la place. */
  let brokenThumbs = $state<Record<string, boolean>>({});

  const shown = $derived(player.shown);
  const shownThumb = $derived(shown && !brokenThumbs[shown.uri] ? thumbnailOf(shown) : null);
  const progress = $derived(
    player.durationMs > 0 ? Math.min(1, player.timeMs / player.durationMs) : 0,
  );
  const label = $derived.by(() => {
    if (!shown) return 'Liste vide';
    if (player.status === 'loading') return 'Chargement…';
    if (player.status === 'playing') return 'En cours';
    if (player.status === 'paused') return 'En pause';
    return player.current ? 'Prêt' : 'À suivre';
  });
  const playLabel = $derived(player.playing ? 'Pause' : 'Lecture');
  const volumeIcon = $derived(
    player.volume === 0 ? 'volume-off' : player.volume < 50 ? 'volume-low' : 'volume',
  );
  const noVolumeHint = 'Spotify ne permet pas de régler le volume depuis l’app : utilise celui de Windows.';
  const listName = $derived(player.list?.name ?? 'Mes sons');

  // ---------- Ajout : lien, ou recherche YouTube ----------

  let resultsEl = $state<HTMLElement>();
  /** Résultat en surbrillance : Entrée le lance. */
  let highlighted = $state(0);

  const searchOpen = $derived(player.searching || player.results !== null);
  const results = $derived(player.results ?? []);
  const listUris = $derived(new Set(player.listTracks.map((track) => track.uri)));

  /** Entrée : ajoute le lien ; sinon cherche le titre ; ou, si c'est déjà la recherche
   *  affichée, lance le résultat en surbrillance. */
  async function submit(event: SubmitEvent) {
    event.preventDefault();
    const text = entry.trim();
    if (!text || player.adding) return;
    if (looksLikeLink(text)) {
      player.closeSearch();
      const refocus = document.activeElement === entryEl;
      if (await player.add(text)) entry = '';
      if (refocus) refocusEntry();
      return;
    }
    const shownSearch = !player.searching && text === player.searchQuery;
    const chosen = shownSearch ? results[highlighted] : undefined;
    if (chosen) {
      await pick(chosen);
      return;
    }
    highlighted = 0;
    await player.search(text);
    resultsEl?.scrollTo(0, 0);
  }

  async function pick(result: SearchResult) {
    if (player.adding) return;
    const refocus = document.activeElement === entryEl;
    if (await player.playFound(result)) entry = '';
    if (refocus) refocusEntry();
  }

  /** Le champ est désactivé pendant un ajout : il perd le focus, on le lui rend. */
  async function refocusEntry() {
    await tick();
    entryEl?.focus();
  }

  async function onEntryKey(event: KeyboardEvent) {
    if (event.key === 'Escape' && searchOpen) {
      event.preventDefault();
      player.closeSearch();
      return;
    }
    if (results.length === 0 || (event.key !== 'ArrowDown' && event.key !== 'ArrowUp')) return;
    event.preventDefault();
    const step = event.key === 'ArrowDown' ? 1 : -1;
    highlighted = (highlighted + step + results.length) % results.length;
    await tick();
    resultsEl?.querySelector('.active')?.scrollIntoView({ block: 'nearest' });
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

  /** Clic sur un son de la liste : le lance (ou met en pause / reprend si c'est celui en cours). */
  function choose(id: number) {
    if (id === player.currentId && player.status !== 'idle') player.toggle();
    else player.playTrack(id);
  }

  function thumbBroken(uri: string) {
    brokenThumbs[uri] = true;
  }

  // ---------- Glisser-déposer des sons ----------
  // Comme pour les tâches : le son saisi par sa poignée suit la souris ; dès qu'il passe
  // la moitié d'un voisin, l'ordre change et les autres glissent à leur place.
  // Au lâcher, le nouvel ordre est enregistré.

  const EDGE_PX = 32; // près du haut ou du bas de la liste : défilement automatique
  const SCROLL_PX_PER_MS = 0.5; // vitesse maximale du défilement automatique (500 px/s)

  let listEl = $state<HTMLElement>();
  let dragId = $state<number | null>(null); // son glissé
  let dragOrder = $state<number[]>([]); // ordre provisoire de la liste (lui compris)
  let dragOffset = $state(0); // décalage vertical du son glissé
  let dragList: ListId = null; // liste où il a été saisi
  let startOrder: number[] = [];
  let grabDelta = 0; // où le son a été saisi, depuis son bord haut
  let pointer: PointerEvent | null = null; // dernière position du pointeur pendant le glisser
  let scrollFrame = 0;
  let lastFrame = 0;
  let scrollCarry = 0; // fraction de pixel pas encore défilée

  /** Sons affichés : pendant un glisser, dans l'ordre provisoire. */
  const tracks = $derived.by(() => {
    if (dragId === null) return player.listTracks;
    const byId = new Map(player.listTracks.map((track) => [track.id, track]));
    return dragOrder.map((id) => byId.get(id)).filter((track) => track !== undefined);
  });

  function elOf(id: number) {
    return listEl?.querySelector<HTMLElement>(`[data-id="${id}"]`) ?? null;
  }

  // offsetTop (mesuré depuis la liste, en position: relative) ignore les animations en cours.
  const middleOf = (el: HTMLElement) => el.offsetTop + el.offsetHeight / 2;

  /** Position du pointeur dans le contenu de la liste (défilement compris). */
  function pointerY(event: PointerEvent): number {
    if (!listEl) return 0;
    return event.clientY - listEl.getBoundingClientRect().top + listEl.scrollTop;
  }

  /** Décalage qui garde le son sous le pointeur, sans sortir du contenu de la liste
   *  (sinon il agrandit la zone à faire défiler et la liste défile sans fin). */
  function offsetFor(el: HTMLElement, top: number): number {
    const last = listEl?.lastElementChild as HTMLElement | null;
    const bottom = last ? last.offsetTop + last.offsetHeight : 0;
    return Math.max(0, Math.min(top, bottom - el.offsetHeight)) - el.offsetTop;
  }

  /** À chaque image pendant un glisser : fait défiler la liste si le pointeur approche
   *  de son haut ou de son bas, plus vite à l'approche du bord. */
  function scrollLoop(time: number) {
    scrollFrame = requestAnimationFrame(scrollLoop);
    const elapsed = lastFrame ? Math.min(time - lastFrame, 50) : 0;
    lastFrame = time;
    if (!listEl || !pointer) return;

    const box = listEl.getBoundingClientRect();
    const y = pointer.clientY;
    const depth =
      y < box.top + EDGE_PX
        ? y - (box.top + EDGE_PX)
        : y > box.bottom - EDGE_PX
          ? y - (box.bottom - EDGE_PX)
          : 0;
    if (depth === 0) {
      scrollCarry = 0;
      return;
    }
    scrollCarry += Math.max(-1, Math.min(1, depth / EDGE_PX)) * SCROLL_PX_PER_MS * elapsed;
    const step = Math.trunc(scrollCarry);
    if (step === 0) return;
    scrollCarry -= step;
    const before = listEl.scrollTop;
    listEl.scrollTop += step;
    // Le contenu a bougé sous le pointeur : on replace le son glissé.
    if (listEl.scrollTop !== before) onDragMove(pointer);
  }

  function grab(id: number, event: PointerEvent) {
    if (event.button !== 0 || !listEl) return;
    const el = elOf(id);
    if (!el) return;
    event.preventDefault();
    dragList = player.listId;
    startOrder = player.listTracks.map((track) => track.id);
    dragOrder = [...startOrder];
    dragId = id;
    dragOffset = 0;
    grabDelta = pointerY(event) - el.offsetTop;
    pointer = null;
    lastFrame = 0;
    scrollCarry = 0;
    scrollFrame = requestAnimationFrame(scrollLoop);
    document.body.classList.add('dragging');
    window.addEventListener('pointermove', onDragMove);
    window.addEventListener('pointerup', onDragEnd);
    window.addEventListener('pointercancel', onDragEnd);
  }

  async function onDragMove(event: PointerEvent) {
    if (dragId === null) return;
    const el = elOf(dragId);
    if (!el) return;
    pointer = event;

    const top = pointerY(event) - grabDelta;
    const middle = top + el.offsetHeight / 2;
    // Nouvelle place : nombre de voisins dont le milieu est au-dessus.
    const others = dragOrder.filter((id) => id !== dragId);
    const index = others.filter((id) => {
      const other = elOf(id);
      return other !== null && middleOf(other) < middle;
    }).length;
    if (index !== dragOrder.indexOf(dragId)) {
      others.splice(index, 0, dragId);
      dragOrder = others;
      await tick();
    }

    if (dragId === null) return; // lâché pendant l'attente
    const current = elOf(dragId);
    if (current) dragOffset = offsetFor(current, top);
  }

  function stopDragging() {
    window.removeEventListener('pointermove', onDragMove);
    window.removeEventListener('pointerup', onDragEnd);
    window.removeEventListener('pointercancel', onDragEnd);
    cancelAnimationFrame(scrollFrame);
    pointer = null;
    document.body.classList.remove('dragging');
  }

  function onDragEnd() {
    stopDragging();
    const id = dragId;
    const order = dragOrder;
    dragId = null;
    dragOrder = [];
    dragOffset = 0;
    if (id !== null && order.join(',') !== startOrder.join(',')) player.reorder(dragList, order);
  }

  onDestroy(() => {
    stopDragging();
    player.closeSearch();
  });

  /** Flèches ↑/↓ sur une poignée : monte ou descend le son d'un cran. */
  async function onGripKey(id: number, event: KeyboardEvent) {
    if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
    event.preventDefault();
    const ids = player.listTracks.map((track) => track.id);
    const from = ids.indexOf(id);
    const to = from + (event.key === 'ArrowUp' ? -1 : 1);
    if (from < 0 || to < 0 || to >= ids.length) return;
    [ids[from], ids[to]] = [ids[to], ids[from]];
    player.reorder(player.listId, ids);
    await tick();
    elOf(id)?.querySelector<HTMLElement>('.grip')?.focus(); // le focus suit le son
  }
</script>

<div class="playlist">
  <section class="player" class:live={player.status === 'playing'} aria-label="Lecteur">
    <div class="top">
      <div class="art">
        <Icon name="music" size={26} />
        {#if shown && shownThumb}
          <img src={shownThumb} alt="" onerror={() => thumbBroken(shown.uri)} />
        {/if}
      </div>
      <div class="info">
        <span class="label" class:on={player.status === 'playing'}>{label}</span>
        <span class="title">{shown?.title ?? 'Aucun son'}</span>
        <span class="author">
          {shown ? subtitleOf(shown) : 'Cherche un titre ou colle un lien ci-dessous.'}
        </span>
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
        aria-label="Position dans le son"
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
          disabled={!shown}
          title="Précédent"
          aria-label="Son précédent"
        >
          <Icon name="skip-back" size={18} />
        </button>
        <button
          class="play"
          onclick={player.toggle}
          disabled={!shown}
          title={playLabel}
          aria-label={playLabel}
        >
          <Icon name={player.playing ? 'pause' : 'play'} size={22} />
        </button>
        <button
          class="skip"
          onclick={player.next}
          disabled={!shown}
          title="Suivant"
          aria-label="Son suivant"
        >
          <Icon name="skip-forward" size={18} />
        </button>
      </div>
      <div
        class="volume"
        class:off={!player.canSetVolume}
        title={player.canSetVolume ? undefined : noVolumeHint}
        onwheel={player.wheelVolume}
      >
        <button
          class="mute"
          onclick={player.toggleMute}
          disabled={!player.canSetVolume}
          title={player.canSetVolume
            ? player.volume === 0
              ? 'Remettre le son'
              : 'Couper le son'
            : noVolumeHint}
          aria-label={player.volume === 0 ? 'Remettre le son' : 'Couper le son'}
        >
          <Icon name={volumeIcon} size={18} />
        </button>
        <VolumeSlider />
      </div>
    </div>

    {#if player.preview}
      <p class="preview">
        Extrait de 30 s : Spotify ne joue les titres en entier que si tu es connecté.
        <button class="link" onclick={player.openSpotifyLogin}>Se connecter à Spotify</button>
      </p>
    {/if}
  </section>

  <PlaylistPicker />

  <form class="add" onsubmit={submit}>
    <input
      bind:this={entryEl}
      bind:value={entry}
      oninput={() => (player.addError = null)}
      onkeydown={onEntryKey}
      placeholder={player.adding
        ? 'Ajout…'
        : '+ Chercher un titre, ou coller un lien YouTube / Spotify'}
      disabled={player.adding}
      autocomplete="off"
      spellcheck="false"
      aria-label="Titre à chercher sur YouTube, ou lien YouTube ou Spotify à ajouter"
    />
  </form>
  {#if player.addError}
    <p class="add-error" role="alert">{player.addError}</p>
  {/if}

  {#if searchOpen}
    <div class="list-head">
      <h2 class="label">
        {player.searching
          ? 'Recherche…'
          : `Résultats YouTube${results.length > 0 ? ` · ${results.length}` : ''}`}
      </h2>
      <button class="play-list" onclick={player.closeSearch} title="Revenir à la liste (Échap)">
        <Icon name="close" size={11} /> Fermer
      </button>
    </div>
    {#if results.length > 0}
      <ul class="list" class:stale={player.searching} bind:this={resultsEl}>
        {#each results as result, index (result.videoId)}
          {@const uri = `youtube:${result.videoId}`}
          {@const blocked = player.blocked[result.videoId] ?? false}
          <li class="result" class:active={index === highlighted} class:blocked>
            <button
              class="row"
              onclick={() => pick(result)}
              onpointerenter={() => (highlighted = index)}
              title={blocked
                ? NOT_EMBEDDABLE
                : listUris.has(uri)
                  ? `Déjà dans « ${listName} » : le lancer`
                  : `Ajouter à « ${listName} » et lancer`}
            >
              <span class="thumb">
                <Icon name="music" size={14} />
                {#if !brokenThumbs[uri]}
                  <img
                    src={thumbnailUrl(result.videoId)}
                    alt=""
                    loading="lazy"
                    onerror={() => thumbBroken(uri)}
                  />
                {/if}
              </span>
              <span class="text">
                <span class="track-title">{result.title}</span>
                <span class="track-author">{result.author}</span>
              </span>
              {#if result.live}
                <span class="live-tag">Direct</span>
              {:else}
                <span class="duration">
                  {result.durationMs !== null ? formatMedia(result.durationMs) : ''}
                </span>
              {/if}
            </button>
          </li>
        {/each}
      </ul>
    {:else if player.searching}
      <p class="empty">Recherche de « {player.searchQuery} » sur YouTube…</p>
    {:else}
      <p class="empty">Aucune vidéo trouvée pour « {player.searchQuery} ».</p>
    {/if}
  {:else}
    <div class="list-head">
      <h2 class="label">
        {listName}{player.listTracks.length > 0 ? ` · ${player.listTracks.length}` : ''}
      </h2>
      {#if player.listTracks.length > 0}
        <button class="play-list" onclick={() => player.playList(player.listId)}>
          <Icon name="play" size={11} /> Tout lire
        </button>
      {/if}
    </div>
    {#if player.listTracks.length > 0}
      <ul class="list" bind:this={listEl}>
        {#each tracks as track (track.id)}
          {@const isCurrent = track.id === player.currentId}
          {@const thumb = brokenThumbs[track.uri] ? null : thumbnailOf(track)}
          <li
            class="track"
            class:current={isCurrent}
            class:live={isCurrent && player.playing}
            class:dragged={dragId === track.id}
            data-id={track.id}
            style:transform={dragId === track.id ? `translateY(${dragOffset}px)` : null}
            animate:move={{ duration: dragId === track.id ? 0 : 160 }}
          >
            <button
              class="grip"
              aria-label="Déplacer « {track.title} » (glisser, ou flèches haut et bas)"
              title="Glisser pour déplacer"
              onpointerdown={(event) => grab(track.id, event)}
              onkeydown={(event) => onGripKey(track.id, event)}
            >
              <Icon name="grip" size={14} />
            </button>
            <button class="row" onclick={() => choose(track.id)} title="Lire « {track.title} »">
              <span class="thumb">
                <Icon name="music" size={14} />
                {#if thumb}
                  <img src={thumb} alt="" loading="lazy" onerror={() => thumbBroken(track.uri)} />
                {/if}
              </span>
              <span class="text">
                <span class="track-title">{track.title}</span>
                <span class="track-author">{subtitleOf(track)}</span>
              </span>
              <span class="duration">
                {track.durationMs !== null ? formatMedia(track.durationMs) : ''}
              </span>
            </button>
            <button
              class="delete"
              onclick={() => player.remove(track.id)}
              title="Retirer de la liste"
              aria-label="Retirer « {track.title} » de la liste"
            >
              <Icon name="close" size={13} />
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="empty">
        Cherche un titre sur YouTube, ou colle le lien d'une vidéo YouTube ou d'un titre, album,
        playlist ou podcast Spotify : il s'ajoute à cette liste.
      </p>
    {/if}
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

  .mute:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
  }

  /* Spotify : le volume ne se règle pas depuis l'app. */
  .volume.off {
    opacity: 0.45;
  }

  .preview {
    margin: 0;
    padding-top: 8px;
    border-top: 1px solid var(--line);
    font-size: 12.5px;
    color: var(--muted);
  }

  .link {
    color: var(--text);
    font-weight: 600;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .link:hover {
    color: var(--live);
  }

  .list-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 24px;
  }

  .list-head .label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .play-list {
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 3px 9px;
    border-radius: 7px;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
    white-space: nowrap;
  }

  .play-list:hover {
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
    /* position: relative → positions (offsetTop) mesurées depuis la liste */
    position: relative;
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
    grid-template-columns: 16px minmax(0, 1fr) 28px;
    align-items: center;
    gap: 2px;
    padding: 0 6px 0 4px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid transparent;
    /* au lâcher, le son glisse jusqu'à sa place */
    transition: transform 0.15s ease;
  }

  .track.dragged {
    position: relative;
    z-index: 2;
    transition: none;
    filter: drop-shadow(0 8px 16px var(--shadow));
  }

  .grip {
    width: 16px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 4px;
    color: var(--muted);
    cursor: grab;
    touch-action: none; /* le glisser ne fait pas défiler la liste */
    opacity: 0.55;
  }

  .track:hover .grip,
  .grip:focus-visible {
    opacity: 1;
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
    padding: 6px 4px;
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

  /* ---------- Résultats de recherche ---------- */

  /* Une nouvelle recherche est en cours : les anciens résultats s'effacent un peu. */
  .list.stale {
    opacity: 0.5;
  }

  .result {
    padding: 0 6px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid transparent;
  }

  .result.active {
    border-color: var(--line);
  }

  .result.blocked {
    opacity: 0.45;
  }

  .live-tag {
    font: 600 10.5px var(--font-digits);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--danger);
  }
</style>
