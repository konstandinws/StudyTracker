<script lang="ts">
  // Choix de la liste affichée : « Mes sons » ou une playlist (menu déroulant),
  // création, renommage et suppression d'une playlist.
  import { player, type ListId } from '../lib/player.svelte';
  import Icon from './Icon.svelte';

  let open = $state(false);
  /** Saisie du nom : nouvelle playlist, ou renommage de celle affichée. */
  let editing = $state<'new' | 'rename' | null>(null);
  let name = $state('');
  let saving = $state(false);
  let confirmingDelete = $state(false);
  let confirmTimer: ReturnType<typeof setTimeout> | undefined;
  let root = $state<HTMLElement>();

  const label = $derived(player.list?.name ?? 'Mes sons');
  const countOf = (id: ListId) => player.tracks.filter((track) => track.playlistId === id).length;

  function choose(id: ListId) {
    player.selectList(id);
    open = false;
    confirmingDelete = false;
  }

  function startCreate() {
    open = false;
    name = '';
    editing = 'new';
  }

  function startRename() {
    if (!player.list) return;
    name = player.list.name;
    editing = 'rename';
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    const value = name.trim();
    if (!value || saving) return;
    saving = true;
    const ok =
      editing === 'rename' && player.list
        ? await player.renamePlaylist(player.list.id, value)
        : await player.createPlaylist(value);
    saving = false;
    if (ok) editing = null;
  }

  // Suppression en deux clics, pour éviter les accidents.
  function onDelete() {
    if (!player.list) return;
    if (!confirmingDelete) {
      confirmingDelete = true;
      confirmTimer = setTimeout(() => (confirmingDelete = false), 3000);
      return;
    }
    clearTimeout(confirmTimer);
    confirmingDelete = false;
    player.deletePlaylist(player.list.id);
  }

  // Le menu se ferme en cliquant ailleurs ou avec Échap.
  function onWindowPointerDown(event: PointerEvent) {
    if (open && root && !root.contains(event.target as Node)) open = false;
  }

  function onKey(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    if (open) open = false;
    else if (editing) editing = null;
  }

  function focusAndSelect(node: HTMLInputElement) {
    node.focus();
    node.select();
  }
</script>

<svelte:window onpointerdown={onWindowPointerDown} onkeydown={onKey} />

<div class="picker" bind:this={root}>
  {#if editing}
    <form class="name-form" onsubmit={submit}>
      <input
        bind:value={name}
        use:focusAndSelect
        placeholder="Nom de la playlist"
        maxlength="200"
        autocomplete="off"
        aria-label="Nom de la playlist"
      />
      <button type="submit" class="ok" disabled={!name.trim() || saving}>
        {editing === 'new' ? 'Créer' : 'Renommer'}
      </button>
      <button type="button" class="cancel" onclick={() => (editing = null)}>Annuler</button>
    </form>
  {:else}
    <div class="select-wrap">
      <button
        class="select"
        aria-haspopup="listbox"
        aria-expanded={open}
        title="Choisir une liste"
        onclick={() => (open = !open)}
      >
        <Icon name="music" size={15} />
        <span class="name">{label}</span>
        <span class="count">{countOf(player.listId)}</span>
        <span class="chevron" class:up={open}><Icon name="chevron-down" size={14} /></span>
      </button>

      {#if open}
        <ul class="menu" role="listbox" aria-label="Listes">
          <li>
            <button
              role="option"
              aria-selected={player.listId === null}
              onclick={() => choose(null)}
            >
              <span class="name">Mes sons</span>
              <span class="count">{countOf(null)}</span>
            </button>
          </li>
          {#if player.playlists.length > 0}
            <li class="group" aria-hidden="true">Mes playlists</li>
            {#each player.playlists as playlist (playlist.id)}
              <li>
                <button
                  role="option"
                  aria-selected={player.listId === playlist.id}
                  onclick={() => choose(playlist.id)}
                >
                  <span class="name">{playlist.name}</span>
                  <span class="count">{countOf(playlist.id)}</span>
                </button>
              </li>
            {/each}
          {/if}
          <li class="separator" aria-hidden="true"></li>
          <li>
            <button class="menu-create" onclick={startCreate}>
              <Icon name="plus" size={14} /> Créer une playlist
            </button>
          </li>
        </ul>
      {/if}
    </div>

    {#if player.list}
      <button class="icon" onclick={startRename} title="Renommer la playlist" aria-label="Renommer la playlist">
        <Icon name="pencil" size={14} />
      </button>
      <button
        class="icon danger"
        class:confirm={confirmingDelete}
        onclick={onDelete}
        title="Supprimer la playlist et ses sons"
        aria-label="Supprimer la playlist et ses sons"
      >
        {#if confirmingDelete}Supprimer ?{:else}<Icon name="trash" size={14} />{/if}
      </button>
    {/if}

    <button class="create" onclick={startCreate} title="Créer une playlist">
      <Icon name="plus" size={14} />
      Créer une playlist
    </button>
  {/if}
</div>

<style>
  .picker {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .select-wrap {
    position: relative;
    flex: 1;
    min-width: 0;
  }

  .select {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 10px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--surface);
    text-align: left;
  }

  .select:hover {
    background: var(--surface-2);
  }

  .select .name {
    flex: 1;
    min-width: 0;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .count {
    font: 500 11.5px var(--font-digits);
    color: var(--muted);
  }

  .chevron {
    display: grid;
    color: var(--muted);
    transition: transform 0.15s;
  }

  .chevron.up {
    transform: rotate(180deg);
  }

  .menu {
    position: absolute;
    z-index: 20;
    top: calc(100% + 4px);
    left: 0;
    right: 0;
    max-height: 260px;
    overflow-y: auto;
    list-style: none;
    margin: 0;
    padding: 4px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--surface-solid);
    box-shadow: 0 12px 30px var(--shadow);
  }

  .menu button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 9px;
    border-radius: 7px;
    text-align: left;
  }

  .menu button:hover {
    background: var(--surface-2);
  }

  .menu button[aria-selected='true'] {
    font-weight: 600;
  }

  .menu .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .group {
    padding: 8px 9px 3px;
    font: 500 10.5px var(--font-digits);
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--muted);
  }

  .separator {
    height: 1px;
    margin: 4px 2px;
    background: var(--line);
  }

  .menu-create {
    color: var(--muted);
  }

  .menu-create:hover {
    color: var(--text);
  }

  .icon {
    min-width: 32px;
    height: 32px;
    flex: none;
    display: grid;
    place-items: center;
    padding: 0 6px;
    border-radius: 8px;
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
  }

  .icon:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .icon.danger:hover,
  .icon.confirm {
    color: var(--danger);
  }

  .icon.confirm {
    background: var(--surface-2);
  }

  .create {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 7px 11px;
    border-radius: 10px;
    font-size: 13px;
    font-weight: 600;
    background: var(--accent);
    color: var(--accent-ink);
    white-space: nowrap;
  }

  .create:hover {
    opacity: 0.85;
  }

  .name-form {
    flex: 1;
    display: flex;
    gap: 6px;
  }

  .name-form input {
    flex: 1;
    min-width: 0;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 7px 11px;
  }

  .name-form input:focus {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .name-form button {
    padding: 7px 12px;
    border-radius: 10px;
    font-size: 13px;
    font-weight: 600;
  }

  .ok {
    background: var(--accent);
    color: var(--accent-ink);
  }

  .cancel {
    color: var(--muted);
  }

  .cancel:hover {
    background: var(--surface-2);
    color: var(--text);
  }
</style>
