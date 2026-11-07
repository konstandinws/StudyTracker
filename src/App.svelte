<script lang="ts">
  import { onMount } from 'svelte';
  import { tracker } from './lib/tracker.svelte';
  import FullView from './components/FullView.svelte';
  import MiniView from './components/MiniView.svelte';
  import YouTubeHost from './components/YouTubeHost.svelte';

  onMount(() => {
    tracker.init();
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
<YouTubeHost />
