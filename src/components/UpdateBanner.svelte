<script lang="ts">
  import { slide } from 'svelte/transition';
  import { updater } from '../lib/updater.svelte';
  import Icon from './Icon.svelte';

  const shown = $derived(updater.phase !== 'idle' && !(updater.phase === 'available' && updater.dismissed));
  const percent = $derived(updater.progress === null ? null : Math.round(updater.progress * 100));
</script>

{#if shown}
  <div class="banner" role="status" transition:slide={{ duration: 160 }}>
    {#if updater.phase === 'available'}
      <span class="text">Version {updater.version} disponible</span>
      <button class="primary" onclick={() => updater.install()}>Mettre à jour</button>
      <button
        class="icon-btn"
        onclick={() => (updater.dismissed = true)}
        title="Plus tard"
        aria-label="Fermer : mettre à jour plus tard"
      >
        <Icon name="close" size={14} />
      </button>
    {:else if updater.phase === 'downloading'}
      <span class="text">Téléchargement de la version {updater.version}…{percent === null ? '' : ` ${percent} %`}</span>
      <span class="bar" aria-hidden="true">
        <span class="fill" class:indeterminate={percent === null} style:width={percent === null ? null : `${percent}%`}></span>
      </span>
    {:else if updater.phase === 'installing'}
      <span class="text">Installation… l'app va redémarrer.</span>
    {:else if updater.phase === 'error'}
      <span class="text error" title={updater.error ?? ''}>La mise à jour a échoué.</span>
      <button class="primary" onclick={() => updater.install()}>Réessayer</button>
    {/if}
  </div>
{/if}

<style>
  .banner {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 8px 7px 12px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid var(--line);
    font-size: 12.5px;
  }

  .text {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .error {
    color: var(--danger);
  }

  .primary {
    padding: 4px 10px;
    border-radius: 7px;
    font-weight: 600;
    background: var(--accent);
    color: var(--accent-ink);
  }

  .icon-btn {
    width: 24px;
    height: 24px;
    border-radius: 6px;
    display: grid;
    place-items: center;
    color: var(--muted);
  }

  .icon-btn:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .bar {
    width: 90px;
    height: 4px;
    border-radius: 2px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .fill {
    display: block;
    height: 100%;
    background: var(--live);
    transition: width 0.2s;
  }

  .fill.indeterminate {
    width: 40%;
    animation: slide 1.1s ease-in-out infinite;
  }

  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(250%);
    }
  }
</style>
