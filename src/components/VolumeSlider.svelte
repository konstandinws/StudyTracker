<script lang="ts">
  // Curseur de volume de la musique (onglet Playlist et mode mini).
  import { player } from '../lib/player.svelte';

  let { width = 84 }: { width?: number } = $props();
</script>

<input
  type="range"
  min="0"
  max="100"
  step="1"
  value={player.volume}
  disabled={!player.canSetVolume}
  oninput={(event) => player.setVolume(Number(event.currentTarget.value))}
  style:width="{width}px"
  style:--level="{player.volume}%"
  aria-label="Volume"
  aria-valuetext="{player.volume} %"
  title="Volume : {player.volume} %"
/>

<style>
  /* Piste fine, partie remplie aux couleurs du thème. */
  input {
    height: 16px;
    margin: 0;
    flex: none;
    appearance: none;
    background: transparent;
    cursor: pointer;
  }

  input::-webkit-slider-runnable-track {
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(
      to right,
      var(--accent) var(--level),
      var(--surface-2) var(--level)
    );
  }

  input::-webkit-slider-thumb {
    appearance: none;
    width: 12px;
    height: 12px;
    margin-top: -4px;
    border-radius: 50%;
    background: var(--accent);
  }

  input:disabled {
    cursor: default;
  }

  input:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
    border-radius: 4px;
  }
</style>
