<script lang="ts">
  // Texte sur une ligne. S'il est trop long pour la place disponible :
  // - mode "auto"  : il défile en boucle tout le temps ;
  // - mode "hover" : il est coupé (fondu à droite) et ne défile qu'au survol.
  // La vitesse est constante, quelle que soit la longueur du texte.
  let { text, mode = 'auto' }: { text: string; mode?: 'auto' | 'hover' } = $props();

  const GAP_PX = 36; // espace entre la fin du texte et sa répétition
  const SPEED_PX_PER_S = 32;

  let box = $state<HTMLElement>();
  let first = $state<HTMLElement>();
  let overflowing = $state(false);
  let distance = $state(0);

  function measure() {
    if (!box || !first) return;
    const textWidth = first.offsetWidth;
    overflowing = textWidth > box.clientWidth + 1;
    distance = textWidth + GAP_PX;
  }

  $effect(() => {
    void text; // re-mesurer quand le texte change
    measure();
    if (!box) return;
    const observer = new ResizeObserver(measure);
    observer.observe(box);
    return () => observer.disconnect();
  });
</script>

<span
  class="marquee"
  class:overflowing
  class:hover-only={mode === 'hover'}
  bind:this={box}
>
  <span
    class="track"
    style:--distance="{distance}px"
    style:--duration="{distance / SPEED_PX_PER_S}s"
  >
    <span bind:this={first}>{text}</span>
    {#if overflowing}
      <span aria-hidden="true" style:padding-left="{GAP_PX}px">{text}</span>
    {/if}
  </span>
</span>

<style>
  .marquee {
    display: block;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
  }

  /* Texte coupé : fondu sur les bords (à droite seulement tant qu'il est immobile) */
  .marquee.overflowing {
    mask-image: linear-gradient(90deg, transparent 0, #000 6px, #000 calc(100% - 14px), transparent);
  }

  .marquee.overflowing.hover-only:not(:hover) {
    mask-image: linear-gradient(90deg, #000 calc(100% - 22px), transparent);
  }

  .track {
    display: inline-block;
    white-space: nowrap;
  }

  .track > span {
    display: inline-block;
  }

  .overflowing:not(.hover-only) .track,
  .overflowing.hover-only:hover .track {
    animation: scroll var(--duration) linear infinite;
  }

  @keyframes scroll {
    from {
      transform: translateX(0);
    }
    to {
      transform: translateX(calc(-1 * var(--distance)));
    }
  }
</style>
