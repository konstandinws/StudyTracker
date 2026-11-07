<script lang="ts">
  type Name =
    | 'play'
    | 'pause'
    | 'stop'
    | 'check'
    | 'shrink'
    | 'expand'
    | 'close'
    | 'sun'
    | 'moon'
    | 'grip'
    | 'folder'
    | 'folder-open'
    | 'folder-plus'
    | 'more';

  let { name, size = 16 }: { name: Name; size?: number } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#if name === 'play'}
    <path d="M8 5.5v13l10.5-6.5z" fill="currentColor" stroke="none" />
  {:else if name === 'pause'}
    <rect x="6.5" y="5" width="4" height="14" rx="1" fill="currentColor" stroke="none" />
    <rect x="13.5" y="5" width="4" height="14" rx="1" fill="currentColor" stroke="none" />
  {:else if name === 'stop'}
    <rect x="6" y="6" width="12" height="12" rx="2" fill="currentColor" stroke="none" />
  {:else if name === 'check'}
    <path d="M5 12.5l4.5 4.5L19 7.5" stroke-width="2.6" />
  {:else if name === 'shrink'}
    <polyline points="4 14 10 14 10 20" />
    <polyline points="20 10 14 10 14 4" />
    <line x1="14" y1="10" x2="21" y2="3" />
    <line x1="3" y1="21" x2="10" y2="14" />
  {:else if name === 'expand'}
    <polyline points="15 3 21 3 21 9" />
    <polyline points="9 21 3 21 3 15" />
    <line x1="21" y1="3" x2="14" y2="10" />
    <line x1="3" y1="21" x2="10" y2="14" />
  {:else if name === 'close'}
    <line x1="6" y1="6" x2="18" y2="18" />
    <line x1="18" y1="6" x2="6" y2="18" />
  {:else if name === 'sun'}
    <circle cx="12" cy="12" r="4" />
    <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" />
  {:else if name === 'moon'}
    <path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" />
  {:else if name === 'grip'}
    {#each [6, 12, 18] as y (y)}
      <circle cx="9" cy={y} r="1.6" fill="currentColor" stroke="none" />
      <circle cx="15" cy={y} r="1.6" fill="currentColor" stroke="none" />
    {/each}
  {:else if name === 'folder' || name === 'folder-plus'}
    <path
      d="M3 7.5A2.5 2.5 0 0 1 5.5 5h3.6l2 2.2h7.4A2.5 2.5 0 0 1 21 9.7v7.8a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5z"
    />
    {#if name === 'folder-plus'}
      <path d="M12 10.8v5.4M9.3 13.5h5.4" />
    {/if}
  {:else if name === 'folder-open'}
    <path d="M3 17.5v-10A2.5 2.5 0 0 1 5.5 5h3.6l2 2.2h6.4A2.5 2.5 0 0 1 20 9.7V11" />
    <path
      d="M3 17.5l2.6-5.3A2 2 0 0 1 7.4 11h13.1a1.3 1.3 0 0 1 1.2 1.8l-2.4 5.6A2.5 2.5 0 0 1 17 20H5.5A2.5 2.5 0 0 1 3 17.5z"
    />
  {:else if name === 'more'}
    {#each [6, 12, 18] as x (x)}
      <circle cx={x} cy="12" r="1.6" fill="currentColor" stroke="none" />
    {/each}
  {/if}
</svg>
