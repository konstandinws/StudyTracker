<script lang="ts">
  // Cadre du lecteur YouTube. Monté une seule fois (dans App) pour que la musique
  // continue en changeant d'onglet ou en passant en mode mini. Il reste invisible :
  // l'onglet Playlist affiche la miniature et ses propres commandes.
  import { onMount } from 'svelte';
  import { player } from '../lib/player.svelte';

  let host = $state<HTMLDivElement>();

  onMount(() => {
    if (host) player.attach(host);
    player.init();
  });
</script>

<div class="youtube-host" bind:this={host} aria-hidden="true" inert></div>

<style>
  /* Dans la fenêtre (un cadre hors de l'écran peut être ralenti), mais transparent et inerte. */
  .youtube-host {
    position: fixed;
    right: 0;
    bottom: 0;
    width: 200px;
    height: 200px;
    overflow: hidden;
    opacity: 0;
    pointer-events: none;
  }
</style>
