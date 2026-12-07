<script lang="ts">
  import { onMount } from 'svelte';
  import { tracker } from './lib/tracker.svelte';
  import { updater } from './lib/updater.svelte';
  import FullView from './components/FullView.svelte';
  import MiniView from './components/MiniView.svelte';
  import MusicHost from './components/MusicHost.svelte';

  onMount(() => {
    tracker.init();
    updater.init();
  });

  // Pose le thème sur <html> et le retient pour le prochain démarrage.
  $effect(() => {
    if (!tracker.settingsLoaded) return;
    const theme = tracker.effectiveTheme;
    document.documentElement.dataset.theme = theme;
    try {
      localStorage.setItem('effective-theme', theme);
    } catch {
      // stockage indisponible : pas grave, on aura juste un flash au démarrage
    }
  });
</script>

{#if tracker.mini}
  <MiniView />
{:else}
  <FullView />
{/if}

<!-- en dehors des vues : la musique continue en mode mini -->
<MusicHost />
