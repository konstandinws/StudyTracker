# Study Tracker

Chrono d'étude de bureau : un chrono principal, une liste de tâches avec un chrono par tâche, et un mode mini toujours visible.

Tauri 2 (Rust) + Svelte 5 (TypeScript). Plan et choix techniques : [`docs/`](./docs).

## Lancer

```bash
npm install          # une seule fois
npm run tauri dev    # lance l'app en mode développement
```

## Vérifier

```bash
cargo test -p study-core   # tests du cœur (chrono, tâches, minuit, crash)
cargo test -p study-tracker # tests de la recherche YouTube (avec internet : ajouter -- --ignored)
npm run check              # vérification TypeScript / Svelte
```

## Construire l'installeur

```bash
npm run tauri build        # → target/release/bundle/
```

## Publier une mise à jour

```bash
npm version patch          # nouvelle version + tag
git push --follow-tags     # GitHub Actions build et publie ; l'app installée propose la mise à jour
```

Détails (clé de signature, secrets) : [`docs/RELEASES.md`](./docs/RELEASES.md).

## Organisation

```
crates/study-core/   logique pure : segments de temps, tâches, projets, playlist, SQLite (aucune dépendance UI)
src-tauri/           coquille Tauri : commandes appelées par l'interface, mode mini, recherche YouTube
src/                 interface Svelte
  lib/               état (tracker.svelte.ts), lecteur (player.svelte.ts, youtube.ts), glisser-déposer (drag.svelte.ts), appels Rust (api.ts), formats
  components/        FullView, MiniView, TaskRow, ProjectRow, ProjectsPanel, ProjectDialog, PlaylistPanel, YouTubeHost, Icon
  styles/            variables de thème (theme.css) et base
docs/                plan, architectures, comparaison Tauri / GPUI
```

Les données sont dans `%APPDATA%\com.studytracker.desktop\study-tracker.db`.
