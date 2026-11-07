<script lang="ts">
  // Fenêtre flottante d'un projet.
  // - Nouveau projet : rien n'est enregistré avant « Créer le projet ».
  // - Projet existant : chaque changement est enregistré tout de suite.
  import { onMount } from 'svelte';
  import { formatDate, formatHm } from '../lib/format';
  import { tracker } from '../lib/tracker.svelte';
  import Icon from './Icon.svelte';
  import TaskRow from './TaskRow.svelte';

  let { target }: { target: 'new' | number } = $props();

  const isNew = $derived(target === 'new');
  const project = $derived(target === 'new' ? null : tracker.project(target));
  const tasks = $derived(
    project ? (tracker.snap?.tasks ?? []).filter((task) => task.projectId === project.id) : [],
  );
  const doneCount = $derived(tasks.filter((task) => task.done).length);

  let dialog = $state<HTMLDialogElement>();
  let nameInput = $state<HTMLInputElement>();
  let descriptionInput = $state<HTMLTextAreaElement>();

  let name = $state('');
  let description = $state('');
  let drafts = $state<string[]>([]); // tâches d'un nouveau projet, pas encore enregistrées
  let newTask = $state('');
  let creating = $state(false);
  let confirmingDelete = $state(false);
  let confirmTimer: ReturnType<typeof setTimeout> | undefined;

  onMount(() => {
    if (project) {
      name = project.name;
      description = project.description;
    }
    dialog?.showModal();
    if (isNew) nameInput?.focus();
    return () => clearTimeout(confirmTimer);
  });

  const isEmptyDraft = $derived(
    !name.trim() && !description.trim() && drafts.length === 0 && !newTask.trim(),
  );

  function close() {
    dialog?.close();
  }

  /** Projet existant : enregistre le nom et la description s'ils ont changé. */
  async function saveDetails() {
    if (!project) return;
    const nextName = name.trim();
    const nextDescription = description.trim();
    if (!nextName) {
      name = project.name; // un projet garde toujours un nom
      return;
    }
    if (nextName !== project.name || nextDescription !== project.description) {
      await tracker.updateProject(project.id, nextName, nextDescription);
    }
  }

  function onClosed() {
    saveDetails();
    tracker.closeProjectDialog();
  }

  // Clic sur le fond assombri : ferme, sauf si un nouveau projet est en cours de saisie.
  function onDialogClick(event: MouseEvent) {
    if (event.target === dialog && (!isNew || isEmptyDraft)) close();
  }

  function onNameKey(event: KeyboardEvent) {
    if (event.key === 'Enter') {
      event.preventDefault();
      descriptionInput?.focus();
    }
  }

  async function onTaskKey(event: KeyboardEvent) {
    if (event.key !== 'Enter') return;
    event.preventDefault();
    const title = newTask.trim();
    if (!title) return;
    if (project) {
      if (await tracker.addTask(title, project.id)) newTask = '';
    } else {
      drafts = [...drafts, title];
      newTask = '';
    }
  }

  function removeDraft(index: number) {
    drafts = drafts.filter((_, i) => i !== index);
  }

  async function create() {
    const projectName = name.trim();
    if (!projectName || creating) return;
    creating = true;
    // Une tâche tapée mais pas encore validée avec Entrée compte aussi.
    const pending = newTask.trim();
    const titles = pending ? [...drafts, pending] : drafts;
    const ok = await tracker.createProject(projectName, description.trim(), titles);
    creating = false;
    if (ok) close();
  }

  // Suppression en deux clics, pour éviter les accidents.
  async function onDelete() {
    if (!project) return;
    if (!confirmingDelete) {
      confirmingDelete = true;
      confirmTimer = setTimeout(() => (confirmingDelete = false), 3000);
      return;
    }
    clearTimeout(confirmTimer);
    if (await tracker.deleteProject(project.id)) close();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={dialog}
  class="dialog"
  aria-labelledby="project-dialog-title"
  onclose={onClosed}
  onclick={onDialogClick}
>
  <div class="panel">
    <header>
      <h2 id="project-dialog-title">{isNew ? 'Nouveau projet' : 'Projet'}</h2>
      <button class="close" onclick={close} aria-label="Fermer" title="Fermer">
        <Icon name="close" size={14} />
      </button>
    </header>

    <div class="body">
      <label class="field">
        <span class="label">Nom</span>
        <input
          bind:this={nameInput}
          bind:value={name}
          onkeydown={onNameKey}
          onblur={saveDetails}
          maxlength="200"
          placeholder="Ex. Partiels de janvier"
          autocomplete="off"
        />
      </label>

      <div class="meta">
        <div class="field">
          <span class="label">Début</span>
          <span class="value">{formatDate(project?.createdAt ?? tracker.now)}</span>
        </div>
        {#if project}
          <div class="field">
            <span class="label">Temps passé</span>
            <span class="value digits">{formatHm(tracker.projectMs(project))}</span>
          </div>
        {/if}
      </div>

      <label class="field">
        <span class="label">Description</span>
        <textarea
          bind:this={descriptionInput}
          bind:value={description}
          onblur={saveDetails}
          rows="3"
          maxlength="1000"
          placeholder="Quelques mots sur le projet (facultatif)"
        ></textarea>
      </label>

      <section class="field">
        <h3 class="label">
          Tâches
          {#if isNew}
            {#if drafts.length > 0}· {drafts.length}{/if}
          {:else if tasks.length > 0}
            · {doneCount}/{tasks.length}
          {/if}
        </h3>

        {#if isNew && drafts.length > 0}
          <ul class="tasks">
            {#each drafts as title, index (index)}
              <li class="draft">
                <span class="draft-title">{title}</span>
                <button
                  class="remove"
                  onclick={() => removeDraft(index)}
                  aria-label="Retirer « {title} »"
                  title="Retirer"
                >
                  <Icon name="close" size={13} />
                </button>
              </li>
            {/each}
          </ul>
        {:else if tasks.length > 0}
          <ul class="tasks">
            {#each tasks as task (task.id)}
              <li><TaskRow {task} sortable={false} showProject={false} /></li>
            {/each}
          </ul>
        {/if}

        <input
          class="add"
          bind:value={newTask}
          onkeydown={onTaskKey}
          placeholder="+ Ajouter une tâche, puis Entrée"
          maxlength="200"
          autocomplete="off"
          aria-label="Nouvelle tâche du projet"
        />
      </section>
    </div>

    <footer class:split={!isNew}>
      {#if isNew}
        <button class="ghost" onclick={close}>Annuler</button>
        <button class="primary" onclick={create} disabled={!name.trim() || creating}>
          Créer le projet
        </button>
      {:else}
        <button class="danger" class:confirm={confirmingDelete} onclick={onDelete}>
          {confirmingDelete ? 'Supprimer le projet et ses tâches ?' : 'Supprimer le projet'}
        </button>
        <button class="primary" onclick={close}>Fermer</button>
      {/if}
    </footer>
  </div>
</dialog>

<style>
  .dialog {
    width: min(440px, calc(100vw - 32px));
    max-height: calc(100vh - 40px);
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 16px;
    background: var(--surface-solid);
    color: var(--text);
    box-shadow: 0 24px 60px var(--shadow);
    overflow: hidden;
  }

  .dialog[open] {
    animation: pop 0.14s ease-out;
  }

  .dialog::backdrop {
    background: rgba(0, 0, 0, 0.45);
  }

  @keyframes pop {
    from {
      opacity: 0;
      transform: translateY(6px) scale(0.98);
    }
  }

  /* Le fond du dialogue n'est jamais visible : un clic sur `dialog` = un clic sur le fond assombri. */
  .panel {
    max-height: calc(100vh - 42px);
    display: flex;
    flex-direction: column;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 14px 4px 18px;
  }

  h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 700;
  }

  .close {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    color: var(--muted);
  }

  .close:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: grid;
    gap: 14px;
    padding: 10px 18px 16px;
  }

  .field {
    display: grid;
    gap: 6px;
    min-width: 0;
  }

  .label {
    margin: 0;
    font: 500 11px/1.2 var(--font-digits);
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--muted);
  }

  .meta {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }

  .value {
    font-size: 13.5px;
  }

  .digits {
    font-family: var(--font-digits);
    font-variant-numeric: tabular-nums;
  }

  input,
  textarea {
    width: 100%;
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 8px 11px;
  }

  textarea {
    resize: none;
    line-height: 1.45;
  }

  input::placeholder,
  textarea::placeholder {
    color: var(--muted);
  }

  input:focus,
  textarea:focus {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .add {
    border-style: dashed;
  }

  .add:focus {
    border-style: solid;
  }

  .tasks {
    /* les lignes de tâche se détachent du fond de la fenêtre */
    --surface: var(--bg);
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
  }

  .draft {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 8px 7px 12px;
    border-radius: 10px;
    background: var(--bg);
  }

  .draft-title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .remove {
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    color: var(--muted);
  }

  .remove:hover {
    color: var(--danger);
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 18px 16px;
    border-top: 1px solid var(--line);
  }

  footer.split {
    justify-content: space-between;
  }

  footer button {
    padding: 7px 14px;
    border-radius: 9px;
    font-size: 13px;
    font-weight: 600;
  }

  .primary {
    background: var(--accent);
    color: var(--accent-ink);
  }

  .primary:hover:not(:disabled) {
    opacity: 0.85;
  }

  .ghost {
    color: var(--muted);
  }

  .ghost:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .danger {
    color: var(--danger);
  }

  .danger:hover,
  .danger.confirm {
    background: var(--surface-2);
  }
</style>
