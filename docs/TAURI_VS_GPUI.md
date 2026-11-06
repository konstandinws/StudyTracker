# Tauri ou GPUI pour Study Tracker

> Comparaison pour **cette app précise** : chrono, to-do list avec glisser-déposer, sous-chronos, mode mini, heatmap, thèmes et fonds, musique plus tard.
> Le plan détaillé côté Tauri est dans [`ARCHITECTURES.md`](./ARCHITECTURES.md).
> État des lieux au 6 novembre 2026.

---

## En bref

- **Tauri** : interface en HTML/CSS/TypeScript affichée par le moteur web de Windows, logique en Rust.
- **GPUI** : tout en Rust. L'interface est dessinée directement par la carte graphique, sans navigateur. C'est le framework de l'éditeur Zed.
- **Pour tes fonctionnalités, Tauri est plus facile presque partout** : champs texte, glisser-déposer, mode mini, tray, fonds flous ou vidéo, animations, musique YouTube.
- **GPUI gagne sur deux points** : un seul programme Rust (pas de pont entre l'interface et la logique, donc la fenêtre mini se synchronise toute seule) et les performances (fluidité, RAM, démarrage).
- **Gros risque GPUI** : fin 2025, l'équipe Zed a annoncé freiner le développement de GPUI pour tout ce qui ne sert pas l'éditeur. L'API change sans prévenir et la doc est mince.
- **Ma recommandation : Tauri** (architecture B), avec le cœur dans une crate Rust séparée. Si tu veux passer à GPUI plus tard, tu gardes tout le cœur.

---

## 1. La différence de fond

```
            TAURI 2                                    GPUI
┌──────────────────────────────┐          ┌──────────────────────────────┐
│ Interface : TS + HTML + CSS  │          │ Interface : Rust             │
│ (Svelte / React…)            │          │ div().flex().bg(…)           │
├──────────────┬───────────────┤          ├──────────────────────────────┤
│   pont IPC   │ JSON          │          │   (aucun pont : même         │
│ invoke / emit│ sérialisé     │          │    programme, appels directs)│
├──────────────┴───────────────┤          ├──────────────────────────────┤
│ Logique : Rust               │          │ Logique : Rust               │
├──────────────────────────────┤          ├──────────────────────────────┤
│ Affichage : WebView2         │          │ Affichage : GPU direct       │
│ (moteur Edge de Windows)     │          │ (DirectX 11 sous Windows)    │
└──────────────────────────────┘          └──────────────────────────────┘
       2 langages, 1 pont                       1 langage, 0 pont
```

| | Tauri 2 | GPUI |
|---|---|---|
| Langage de l'interface | TypeScript + HTML/CSS | Rust |
| Rendu | WebView2 (déjà dans Windows 11) | GPU : DirectX 11 (Windows), Metal (macOS), Vulkan/wgpu (Linux) |
| Interface ↔ logique | Commandes et événements, données converties en JSON | Appels de fonction directs, état partagé |
| Maturité | Version 2 stable depuis fin 2024, semver | Avant 1.0, API qui suit les besoins de Zed |
| Documentation | Doc officielle complète, guides, exemples | gpui.rs + exemples + lire le code de Zed |
| Composants prêts | Tout l'écosystème web (npm) | `gpui-component` (Longbridge, plus de 60 composants), quelques forks |
| Rechargement à chaud | Oui, instantané | Non : recompiler à chaque modification |
| Performances | Largement suffisantes pour un chrono | Excellentes (fluidité, RAM, démarrage) |
| Licence | MIT / Apache 2 | Apache 2 |

---

## 2. Le même écran dans les deux

Un chrono et un bouton Pause / Reprendre.

### Tauri (Svelte + Rust)

Côté interface :

```svelte
<script lang="ts">
  import { timer } from '$lib/features/timer/timer.svelte';
  import { formatHms } from '$lib/core/format';
</script>

<div class="timer">
  <div class="clock">{formatHms(timer.mainSeconds)}</div>
  <button onclick={() => timer.toggle()}>
    {timer.running ? 'Pause' : 'Reprendre'}
  </button>
</div>

<style>
  .timer  { display: flex; flex-direction: column; gap: .5rem; }
  .clock  { font: 700 4rem var(--font-digits); color: var(--text); }
  button  { padding: .5rem 1rem; border-radius: 8px; background: var(--accent); }
</style>
```

Côté Rust, la commande appelée par `timer.toggle()` :

```rust
#[tauri::command]
fn timer_toggle(state: State<'_, AppState>, app: AppHandle) -> Result<TimerSnapshot, Error> {
    let snap = state.timer.lock().unwrap().toggle()?;
    app.emit("timer:changed", &snap)?; // prévient toutes les fenêtres (principale + mini)
    Ok(snap)
}
```

Deux langages, un pont entre les deux. En échange, le style est du CSS : très expressif, modifiable en direct.

### GPUI (tout en Rust)

> Code illustratif : l'API exacte de GPUI change d'une version à l'autre.

```rust
struct TimerView {
    timer: Entity<Timer>, // état partagé, aussi lu par la fenêtre mini
}

impl Render for TimerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<Theme>();
        let timer = self.timer.read(cx);

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_size(px(64.))
                    .text_color(theme.text)
                    .child(format_hms(timer.main_seconds())),
            )
            .child(
                div()
                    .id("toggle")
                    .px_4()
                    .py_2()
                    .rounded_md()
                    .bg(theme.accent)
                    .child(if timer.is_running() { "Pause" } else { "Reprendre" })
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.timer.update(cx, |timer, cx| timer.toggle(cx));
                    })),
            )
    }
}

// Redessiner 4 fois par seconde pour faire tourner le chrono
cx.spawn(async move |this, cx| loop {
    cx.background_executor().timer(Duration::from_millis(250)).await;
    if this.update(cx, |_, cx| cx.notify()).is_err() {
        break;
    }
})
.detach();
```

Un seul langage, pas de pont. Le style ressemble à Tailwind (`.flex().gap_2().px_4()`), mais tout passe par le compilateur Rust : il faut maîtriser les closures, `Entity`, `Context`, `Window` et les emprunts.

---

## 3. Fonctionnalité par fonctionnalité

**Facile** = bibliothèque ou API prête. **Moyen** = faisable, à construire en partie. **Difficile** = gros travail ou contournement.

| Fonctionnalité | Tauri | GPUI | Plus facile avec |
|---|---|---|---|
| Chrono principal + sous-chronos | Facile | Facile | Égalité (GPUI : pas de pont) |
| Tâche active, tâche done | Facile | Facile | Égalité |
| Champ texte (ajouter / renommer une tâche) | Facile | Moyen | **Tauri** |
| Glisser-déposer pour réordonner | Facile | Moyen | **Tauri** |
| Plusieurs listes, déplacer entre listes | Facile | Moyen | **Tauri** |
| Mode mini (fenêtre compacte, au premier plan) | Facile | Moyen | **Tauri** |
| Synchro fenêtre principale ↔ mini | Moyen | Facile | **GPUI** |
| Raccourci global, tray, notifications | Facile | Moyen | **Tauri** |
| SQLite + commit de minuit | Facile | Facile | Égalité (même code Rust) |
| Heatmap + dégradé + infobulle | Facile | Moyen | **Tauri** |
| Thèmes (couleurs, polices) | Facile | Facile | Égalité |
| Fond image ou dégradé | Facile | Facile | Égalité |
| Fond flouté, cartes « vitrées » | Facile | Difficile | **Tauri** |
| Fond vidéo en boucle | Facile | Difficile | **Tauri** |
| Animations | Facile | Moyen | **Tauri** |
| Musique YouTube (lecteur officiel) | Moyen | Difficile | **Tauri** |
| Musique façon bot Discord (yt-dlp + audio) | Moyen | Moyen | Égalité |
| Spotify | Moyen | Difficile | **Tauri** |
| Installeur Windows + mises à jour auto | Facile | Moyen | **Tauri** |
| Fluidité, RAM, démarrage | Bon | Excellent | **GPUI** |

**Score : Tauri plus facile sur 12 points, GPUI sur 2, égalité sur 6.**

### Les points qui font la différence

#### Champ texte et to-do list

- **Tauri** : `<input>` gère tout (curseur, sélection, copier-coller, accents, IME).
- **GPUI** : le framework de base n'a pas de champ texte prêt à l'emploi (l'éditeur de Zed est un composant à part). Il faut celui de `gpui-component` ou en écrire un.

#### Glisser-déposer

- **Tauri** : `svelte-dnd-action` ou `dnd-kit` réordonnent une liste avec animation en quelques lignes.
- **GPUI** : il y a les briques de base (`on_drag`, `drag_over`, `on_drop` avec une donnée typée), mais la logique de réordonnancement, le repère d'insertion et l'animation sont à écrire :

```rust
// Illustratif
div()
    .id(("task", task.id))
    .on_drag(DraggedTask(task.id), |drag, _offset, _window, cx| cx.new(|_| drag.clone())) // aperçu sous la souris
    .drag_over::<DraggedTask>(|style, _, _, _| style.border_t_2().border_color(accent))  // repère d'insertion
    .on_drop(cx.listener(move |this, dragged: &DraggedTask, _window, cx| {
        this.move_task(dragged.0, index, cx);
    }))
```

#### Mode mini

- **Tauri** : API documentée. `setSize`, `setAlwaysOnTop(true)`, `setDecorations(false)`, une zone `data-tauri-drag-region` pour déplacer la fenêtre, transparence dans la config.
- **GPUI** : ouvrir une 2ᵉ fenêtre sans barre de titre est simple, et elle partage l'état sans effort. Mais « toujours au premier plan » n'est pas une option claire et multiplateforme. Des apps GPUI comme Ropy appellent directement l'API Win32 (`SetWindowPos` avec `HWND_TOPMOST`).

```rust
// Illustratif
cx.open_window(
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(320.), px(96.)), cx))),
        titlebar: None,
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        is_movable: true,
        ..Default::default()
    },
    |_, cx| cx.new(|_| MiniView { timer: timer.clone(), tasks: tasks.clone() }),
)?;
```

#### Synchro entre fenêtres (le gros avantage de GPUI)

- **Tauri** : la fenêtre principale et le mini sont deux pages web séparées. Il faut que Rust garde l'état et prévienne les deux fenêtres par événements (c'est l'architecture B).
- **GPUI** : les deux fenêtres lisent les mêmes `Entity<Timer>` et `Entity<Tasks>`. Un `cx.notify()` et tout se redessine. Rien à synchroniser.

#### Tray, raccourci global, notifications

- **Tauri** : plugins officiels (`global-shortcut`, `notification`, tray intégré).
- **GPUI** : rien d'intégré. Il faut des crates externes (`tray-icon`, `global-hotkey`, `notify-rust`) et faire passer leurs événements dans la boucle de GPUI par un canal, car ils arrivent sur d'autres threads.

#### Thèmes et fonds

- **Couleurs et polices** : égalité. En GPUI, un thème est une `struct Theme` chargée depuis un JSON avec `serde` et stockée comme `Global`. C'est même plus propre qu'en CSS, car typé.
- **Fonds** :

| Effet | Tauri (CSS) | GPUI |
|---|---|---|
| Image de fond | `background-image` | `img()` avec `object_fit` |
| Dégradé | `linear-gradient` | Dégradés linéaires supportés |
| Ombres, coins arrondis | Oui | Oui |
| Flou derrière une carte (verre dépoli) | `backdrop-filter: blur()` | Non (au mieux le fond de la fenêtre, selon l'OS) |
| Vidéo en boucle | `<video loop muted>` | Non : décoder la vidéo (ffmpeg) et afficher les images une par une |
| Filtres, modes de fusion, transitions | Tout CSS | À la main ou absent |

Pour une app que tu veux « très visuelle » avec des fonds personnalisables, c'est l'écart le plus important.

#### Musique

- **Tauri** : le lecteur officiel YouTube (IFrame Player API) tourne dans la webview. Il donne durée, position, playlists. Spotify a aussi un lecteur web.
- **GPUI** : pas de navigateur, donc pas de lecteur YouTube officiel. Trois options :
  1. **WebView de `gpui-component`** (basée sur Wry) : expérimentale, avec beaucoup de limites selon sa propre doc, et elle demande une version modifiée de gpui.
  2. **yt-dlp + lecture audio Rust** (`rodio`), comme les bots Discord : marche bien, mais contraire aux conditions d'utilisation de YouTube, et yt-dlp casse régulièrement.
  3. **Spotify via `librespot`** (client Spotify en Rust) : compte Premium obligatoire.

  Alternative légale qui marche bien dans les deux : des **radios lofi en flux audio direct** (MP3/AAC), lues avec `rodio`.

#### Distribution

- **Tauri** : `tauri build` produit un installeur `.msi` ou `.exe`. Mises à jour auto avec `tauri-plugin-updater`.
- **GPUI** : tu obtiens un `.exe`. Installeur à faire avec `cargo-packager` ou `cargo-wix`, mises à jour à gérer toi-même.

---

## 4. Au quotidien, en développant

| | Tauri | GPUI |
|---|---|---|
| Voir un changement de style | Instantané | Recompiler : quelques secondes à chaque fois, première compilation de plusieurs minutes |
| Inspecter l'interface | DevTools (clic droit → Inspecter, CSS modifiable en direct) | Outils limités |
| Trouver de l'aide | Énorme (tout le web) | Rare : exemples en ligne souvent périmés car l'API bouge |
| Assistants IA (moi compris) | Très fiables sur web + Tauri | Moins fiables : API récente et changeante, plus d'erreurs de compilation à corriger |
| Niveau de Rust demandé | Moyen (le cœur seulement) | Avancé (l'interface aussi : closures, contextes, emprunts) |
| Stabilité | Tauri 2 stable | Avant 1.0, tu épingles une version et les mises à jour cassent |
| Accessibilité (lecteur d'écran) | Celle du navigateur | Pas en standard (seulement via des forks) |

---

## 5. Le risque GPUI en 2026

- **Fin 2025**, un mainteneur de Zed a écrit sur leur Discord (cité sur Hacker News) :
  > « GPUI development is getting some major brakes put on it. We gotta focus on some business relevant work in 2026, and so I'm going to be pushing off anything that isn't directly related to Zed's use case from now on. »

  En clair : ce qui ne sert pas l'éditeur Zed n'est plus prioritaire.
- **Site officiel gpui.rs** : « For the near future, GPUI is tied to Zed, so contributions will need to be made there and kept in sync with it. »
- **Fork communautaire `gpui-ce`** : lancé par un ancien de Zed pour continuer hors de Zed. Des commentateurs notent qu'il est peu actif.
- **`gpui-component`** (Longbridge) : le projet le plus vivant autour de GPUI, utilisé en production pour l'app Longbridge Pro. Il dépend d'une version précise de gpui.

**Ce qui reste solide :** Zed tourne en production sur Windows (DirectX 11 + DirectWrite), macOS et Linux. Le moteur de rendu est éprouvé, et la licence Apache 2 permet de l'utiliser librement.

**Ce que ça veut dire pour toi :** tu épingles une version de gpui (ou celle de gpui-component) et tu évites de la mettre à jour. Des besoins « app de bureau classique » comme le tray ou « toujours au premier plan » ont peu de chances d'arriver officiellement.

### Si tu veux du 100 % Rust mais plus stable

| Framework | Style | En une ligne |
|---|---|---|
| **Iced** | Architecture Elm (messages → état → vue) | Le plus mûr en Rust pur, utilisé par le bureau COSMIC de System76 |
| **Slint** | Langage déclaratif `.slint` + Rust | Version 1.x stable, éditeur avec aperçu en direct, soutenu par une entreprise |
| **egui** | Mode immédiat | Très simple à prendre en main, moins adapté à une app « jolie » |
| **Dioxus** | Façon React, en Rust | Sur le bureau il utilise aussi une webview : proche de Tauri |

---

## 6. Si tu choisis GPUI : l'architecture

```
┌──────────────────── un seul exécutable Rust ─────────────────────┐
│                                                                  │
│   Fenêtre principale               Fenêtre mini                  │
│   ┌────────────────────┐           ┌────────────────────┐        │
│   │ TimerView          │           │ MiniView           │        │
│   │ TaskListView       │           │                    │        │
│   │ HeatmapView        │           │                    │        │
│   └─────────┬──────────┘           └─────────┬──────────┘        │
│             │      lisent et modifient       │                   │
│             ▼                                ▼                   │
│   ┌──────────────────────────────────────────────────────────┐   │
│   │ Entity<Timer> · Entity<Tasks> · Global<Theme>            │   │
│   │ cx.notify() → toutes les vues concernées se redessinent  │   │
│   └────────────────────────────┬─────────────────────────────┘   │
│                                ▼                                 │
│   ┌──────────────────────────────────────────────────────────┐   │
│   │ study-core : segments, tâches, minuit, SQLite (sans UI)  │   │
│   └──────────────────────────────────────────────────────────┘   │
│                                                                  │
└──────────────────────────────────────────────────────────────────┘
```

Dépendances typiques : `gpui` (ou `gpui-component`, qui l'inclut), `rusqlite`, `chrono`, `serde`, `tray-icon`, `global-hotkey`, `notify-rust`, `rodio` (musique), `windows` (toujours au premier plan).

---

## 7. Garder le choix réversible

Quel que soit ton choix, mets toute la logique dans une crate qui **ne connaît aucune interface** :

```
study-tracker/
├─ Cargo.toml              # workspace
├─ crates/
│  └─ study-core/          # segments, tâches, listes, minuit, SQLite, thèmes (structs + JSON)
│                          # testé avec cargo test, aucune dépendance à Tauri ni GPUI
├─ src-tauri/              # option Tauri : commandes fines qui appellent study-core
├─ src/                    #               + interface TypeScript
└─ app-gpui/               # option GPUI  : vues GPUI qui appellent study-core
```

C'est déjà ce que fait l'architecture B de `ARCHITECTURES.md`. Le chrono, les segments, le commit de minuit et la base sont **le même code** dans les deux cas. Seule l'interface change.

Tu peux donc commencer en Tauri et tester GPUI plus tard (par exemple juste pour la fenêtre mini) sans rien jeter.

---

## 8. Effort par phase de la roadmap

| Phase | Tauri | GPUI |
|---|---|---|
| 0 · Fondations | Facile | Moyen (choisir la version de gpui / gpui-component, mise en place) |
| 1 · Chrono | Facile | Facile |
| 2 · Tâches + glisser-déposer | Facile | Moyen à difficile |
| 3 · Mini + tray + raccourci | Facile | Moyen |
| 4 · Historique + heatmap | Facile | Moyen |
| 5 · Thèmes + fonds | Facile (flou et vidéo compris) | Moyen pour couleurs et images, difficile pour flou et vidéo |
| 6 · Musique | Moyen | Difficile |

---

## 9. Recommandation

| Ton objectif principal | Choix |
|---|---|
| Une app finie, très visuelle, avec thèmes, fonds et musique YouTube | **Tauri** (architecture B) |
| Apprendre Rust à fond, perfs maximales, accepter de construire des briques soi-même et de se passer du lecteur YouTube | **GPUI** + `gpui-component` |
| Du 100 % Rust, mais avec une API stable et de la doc | **Iced** ou **Slint** |

**Mon choix pour toi : Tauri, architecture B, avec `study-core` à part.**

Ce que tu as décrit comme important (app très visuelle, fonds et thèmes faciles à changer, mode mini, musique YouTube avec miniature) est nettement plus simple en Tauri. Et GPUI est en pause côté Zed pour tout ce qui ne sert pas l'éditeur. Avec `study-core` séparé, le passage à GPUI reste possible plus tard sans réécrire la logique.

---

## Sources

- [gpui.rs](https://gpui.rs/) : site officiel de GPUI (« tied to Zed »)
- [Hacker News : « Zed also stopped GPUI development for… »](https://news.ycombinator.com/item?id=47003569) : citation du message de Zed, fork gpui-ce
- [gpui-ce](https://github.com/gpui-ce/gpui-ce) : fork communautaire
- [gpui-component (Longbridge)](https://github.com/longbridge/gpui-component) : bibliothèque de composants, WebView expérimentale
- [« GPUI by Zed: The Electron Killer That Never Left Home » (DEV)](https://dev.to/dishant0406/gpui-by-zed-the-electron-killer-that-never-left-home-209o) : retour d'expérience, limites pour les apps hors Zed
- [Hacker News : Zed passe de Blade à wgpu](https://news.ycombinator.com/item?id=47002825) : changement de moteur graphique (Linux)
- [The Register : portage Windows de Zed](https://www.theregister.com/2025/08/22/everything_is_different_on_windows/) : DirectX 11 et DirectWrite
- [Ropy (app GPUI) : fenêtres et tray](https://deepwiki.com/StudentWeis/ropy/3.1-window-management-and-system-tray) : « toujours au premier plan » via Win32
- [Zed is now open source](https://zed.dev/blog/zed-is-now-open-source) : licence Apache 2 de GPUI
