<script lang="ts">
  import { player } from '../lib/player.svelte';
  import { tracker } from '../lib/tracker.svelte';
  import HistoryPanel from './HistoryPanel.svelte';
  import Icon from './Icon.svelte';
  import PlaylistPanel from './PlaylistPanel.svelte';
  import ProjectDialog from './ProjectDialog.svelte';
  import ProjectsPanel from './ProjectsPanel.svelte';
  import TimerPanel from './TimerPanel.svelte';
  import UpdateBanner from './UpdateBanner.svelte';
</script>

<main class="full">
  <header class="top">
    <nav class="tabs" aria-label="Vues">
      <button
        class="tab"
        aria-pressed={tracker.view === 'timer'}
        onclick={() => (tracker.view = 'timer')}
      >
        Chrono
      </button>
      <button
        class="tab"
        aria-pressed={tracker.view === 'projects'}
        onclick={() => (tracker.view = 'projects')}
      >
        Projets
      </button>
      <button
        class="tab"
        aria-pressed={tracker.view === 'playlist'}
        onclick={() => (tracker.view = 'playlist')}
      >
        Playlist
      </button>
      <button
        class="tab"
        aria-pressed={tracker.view === 'history'}
        onclick={() => (tracker.view = 'history')}
      >
        Historique
      </button>
    </nav>
    <div class="top-actions">
      <button
        class="icon-btn"
        onclick={tracker.toggleTheme}
        title={tracker.effectiveTheme === 'dark' ? 'Mode clair' : 'Mode sombre'}
        aria-label={tracker.effectiveTheme === 'dark' ? 'Passer en mode clair' : 'Passer en mode sombre'}
      >
        <Icon name={tracker.effectiveTheme === 'dark' ? 'sun' : 'moon'} />
      </button>
      <button
        class="icon-btn"
        onclick={() => tracker.setMini(true, player.shown !== null)}
        title="Mode mini"
        aria-label="Passer en mode mini"
      >
        <Icon name="shrink" />
      </button>
    </div>
  </header>

  <UpdateBanner />

  {#if tracker.view === 'timer'}
    <TimerPanel />
  {:else if tracker.view === 'projects'}
    <ProjectsPanel />
  {:else if tracker.view === 'playlist'}
    <PlaylistPanel />
  {:else}
    <HistoryPanel />
  {/if}

  {#if tracker.projectDialog !== null}
    {@const target = tracker.projectDialog}
    {#key target}
      <ProjectDialog {target} />
    {/key}
  {/if}

  {#if tracker.error}
    <p class="error" role="alert">{tracker.error}</p>
  {/if}
</main>

<style>
  .full {
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 12px 18px 18px;
  }

  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .tabs {
    display: flex;
    gap: 2px;
  }

  .tab {
    padding: 5px 11px;
    border-radius: 8px;
    font-size: 13px;
    font-weight: 600;
    color: var(--muted);
  }

  .tab:hover {
    color: var(--text);
  }

  .tab[aria-pressed='true'] {
    background: var(--surface-2);
    color: var(--text);
  }

  .top-actions {
    display: flex;
    gap: 2px;
  }

  .icon-btn {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    display: grid;
    place-items: center;
  }

  .icon-btn:hover {
    background: var(--surface-2);
  }

  .error {
    margin: 0;
    padding: 8px 12px;
    border-radius: 8px;
    font-size: 12.5px;
    color: var(--danger);
    background: var(--surface);
    border: 1px solid var(--danger);
  }
</style>
