<script lang="ts">
  import { tracker } from '../lib/tracker.svelte';
  import { formatClock, formatDay } from '../lib/format';
  import Icon from './Icon.svelte';
  import TaskRow from './TaskRow.svelte';

  let newTitle = $state('');

  const current = $derived(tracker.currentTask);
  const hasTime = $derived(tracker.mainMs > 0);
  const mainLabel = $derived(tracker.running ? 'Pause' : hasTime ? 'Reprendre' : 'Démarrer');
  const status = $derived(tracker.running ? 'En cours' : hasTime ? 'En pause' : 'Prêt');

  async function addTask(event: SubmitEvent) {
    event.preventDefault();
    const title = newTitle.trim();
    if (!title) return;
    await tracker.addTask(title);
    newTitle = '';
  }
</script>

<main class="full">
  <header class="top">
    <span class="day">Aujourd'hui · {formatDay(tracker.now)}</span>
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
        onclick={() => tracker.setMini(true)}
        title="Mode mini"
        aria-label="Passer en mode mini"
      >
        <Icon name="shrink" />
      </button>
    </div>
  </header>

  <section class="clock-block" aria-label="Chrono principal">
    <div class="clock-line">
      <div class="clock" class:paused={!tracker.running}>{formatClock(tracker.mainMs)}</div>
      <div class="play-slot">
        <button class="play" onclick={tracker.toggleMain} title={mainLabel} aria-label={mainLabel}>
          <Icon name={tracker.running ? 'pause' : 'play'} size={26} />
        </button>
      </div>
    </div>
    <span class="status" class:live={tracker.running}>{status}</span>
  </section>

  <section class="current" class:live={tracker.running && !!current} aria-label="Tâche en cours">
    <h2 class="label">Tâche en cours</h2>
    {#if current}
      <div class="current-row">
        <span class="current-title">{current.title}</span>
        <span class="current-time">{formatClock(tracker.taskMs(current))}</span>
      </div>
    {:else}
      <p class="empty">
        Aucune tâche lancée. Clique sur ▶ à côté d'une tâche pour la démarrer.
      </p>
    {/if}
  </section>

  <section class="tasks" aria-label="Tâches">
    <h2 class="label">Tâches</h2>
    {#if tracker.snap && tracker.snap.tasks.length > 0}
      <ul>
        {#each tracker.snap.tasks as task (task.id)}
          <TaskRow {task} />
        {/each}
      </ul>
    {:else}
      <p class="empty">Ajoute ta première tâche ci-dessous.</p>
    {/if}
    <form class="add" onsubmit={addTask}>
      <input
        id="new-task"
        bind:value={newTitle}
        placeholder="+ Ajouter une tâche, puis Entrée"
        maxlength="200"
        autocomplete="off"
        aria-label="Nouvelle tâche"
      />
    </form>
  </section>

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
    padding: 14px 18px 18px;
  }

  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .day,
  .label {
    margin: 0;
    font: 500 11px/1.2 var(--font-digits);
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--muted);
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

  .clock-block {
    display: grid;
    gap: 8px;
  }

  .clock-line {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  /* Tout l'espace à droite du chrono ; le bouton y est centré. */
  .play-slot {
    flex: 1;
    display: flex;
    justify-content: center;
  }

  .clock {
    /* rétrécit un peu quand la fenêtre est étroite, pour laisser la place au bouton */
    font: 700 clamp(40px, 13vw, 58px) / 1 var(--font-digits);
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
  }

  .clock.paused {
    color: var(--muted);
  }

  .play {
    width: 56px;
    height: 56px;
    flex: none;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: var(--accent-ink);
  }

  .play:hover {
    opacity: 0.85;
  }

  .status {
    font-size: 12.5px;
    color: var(--muted);
  }

  .status.live {
    color: var(--text);
  }

  .current {
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 12px 14px;
    display: grid;
    gap: 10px;
  }

  .current.live {
    border-color: var(--live);
  }

  .current-row {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .current-title {
    flex: 1;
    min-width: 0;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .current-time {
    font: 600 15px var(--font-digits);
    font-variant-numeric: tabular-nums;
    color: var(--muted);
  }

  .current.live .current-time {
    color: var(--live);
  }

  .empty {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }

  .tasks {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .tasks ul {
    list-style: none;
    margin: 0;
    padding: 0 2px 0 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
    min-height: 0;
  }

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
