# Study Tracker : plan et architectures

> App de bureau de suivi d'études.
> Stack visée : **Tauri 2 (Rust) + TypeScript**, sans Electron.
> Comparaison avec une interface 100 % Rust (GPUI) : voir [`TAURI_VS_GPUI.md`](./TAURI_VS_GPUI.md).

---

## 1. Ce que fait l'app

| Fonctionnalité | Détail |
|---|---|
| Chrono principal | Compte tout le temps d'étude de la journée. Il continue quand on change de tâche. |
| To-do list | Plusieurs listes, ajouter / modifier / supprimer, glisser-déposer pour réordonner ou changer de liste. |
| Sous-chronos | Chaque tâche a son propre chrono. |
| Tâche active | « Actuellement je fais cette tâche-là ». Une seule à la fois. |
| Tâche done | Cocher une tâche comme faite. |
| Mode mini | Petit rectangle toujours visible : le chrono, et la tâche en cours en dessous. |
| Historique | Heatmap façon GitHub. La journée est « commitée » automatiquement à minuit. |
| Thèmes | Changer facilement de couleurs, de fond, de police. |
| Musique (futur) | Coller un lien YouTube / Spotify, afficher miniature + titre + barre de progression. |

Maquette de la fenêtre principale :

```
┌──────────────────────────────────────────────────────────────┐
│ Study Tracker                         ● ● ●   [⤡ mini]  — □ ×│
├──────────────────────────────────────────────────────────────┤
│  AUJOURD'HUI · VEN. 6 NOV.                                   │
│  02:14:37                               [ ❚❚ Pause ] [■ Stop]│
│  ● En cours     Sans tâche : 00:17:34                        │
│                                                              │
│ ┌ Tâche en cours ──────────────────────────────────────────┐ │
│ │ ● Séries entières : exos 1 à 12   00:52:18  [✓ Done]     │ │
│ └──────────────────────────────────────────────────────────┘ │
│                                                              │
│  [Aujourd'hui]  Semaine   Projet Rust   +                    │
│  ⋮⋮ ☐ Séries entières : exos 1 à 12      00:52:18   ❚❚       │
│  ⋮⋮ ☐ Fiche thermo : premier principe    00:23:40   ▶        │
│  ⋮⋮ ☐ Lire chap. 7 Réseaux (TCP)         00:00:00   ▶        │
│  ⋮⋮ ☐ TP Rust : ownership                00:00:00   ▶        │
│  ⋮⋮ ☑ Anki : 120 cartes (faite)          00:41:05            │
│  + Ajouter une tâche                                         │
└──────────────────────────────────────────────────────────────┘
```

Mode mini (≈ 320 × 96 px, toujours au premier plan, sans barre de titre) :

```
┌──────────────────────────────────┐
│  02:14:37              ❚❚  ✓  ⤢  │
│  ● Séries entières…    00:52:18  │
└──────────────────────────────────┘
```

---

## 2. La stack

### Pourquoi Tauri plutôt qu'Electron

```
        ELECTRON                               TAURI 2
┌────────────────────────┐            ┌────────────────────────┐
│ Ton code JS / TS       │            │ Ton code TypeScript    │  ← interface
├────────────────────────┤            ├────────────────────────┤
│ Node.js embarqué       │            │ Binaire Rust compilé   │  ← logique, fenêtres, fichiers
├────────────────────────┤            ├────────────────────────┤
│                        │            │ WebView2 de Windows    │  ← déjà installé, pas embarqué
│ Chromium complet       │            └────────────────────────┘
│ embarqué (~100 Mo)     │
└────────────────────────┘
```

Installeur de quelques Mo au lieu de ~100 Mo, moins de RAM.

### Bureau (Rust)

| Rôle | Choix | Pourquoi |
|---|---|---|
| Coquille | **Tauri 2** | Fenêtres natives. TS appelle Rust avec `invoke`, Rust prévient TS avec `emit`. |
| Base de données | **SQLite via `rusqlite`** | Un seul fichier local. Avec l'archi A : `tauri-plugin-sql` depuis TS. |
| Dates | **`chrono`** | « Minuit » = minuit de ton fuseau, heure d'été comprise. |
| Types partagés | **`tauri-specta`** (ou `ts-rs`) | Génère les types TS depuis le Rust. Une commande renommée casse la compilation, pas l'app. |
| Plugins officiels | `window-state`, `global-shortcut`, `notification`, `single-instance`, `dialog`, `fs`, `autostart` | Position mémorisée, raccourci mini/pause, notifications, une seule instance, import d'images de fond, lancement au démarrage. Le tray est inclus dans Tauri 2. |

### Interface (TypeScript)

| Rôle | Choix | Pourquoi |
|---|---|---|
| Build | **Vite + TypeScript strict** | Rechargement instantané. Modèle officiel `create-tauri-app`. |
| Framework | **Svelte 5** (ou React 19 / SolidJS) | Voir § 4. |
| Glisser-déposer | `svelte-dnd-action` · `dnd-kit` (React) · `SortableJS` (tous) | Réordonner, déplacer entre listes. |
| Animations | Transitions Svelte + `animate:flip` · Motion (React) | Tâches qui glissent en place, passage en mode mini. |
| Style & thèmes | **Variables CSS** (design tokens), Tailwind v4 en option | Changer de thème = changer les variables. |
| Heatmap | Composant SVG maison | ~100 lignes, couleurs tirées du thème. |
| Icônes & polices | Lucide, Fontsource | Polices embarquées, aucune requête réseau. |

### Outillage

| Rôle | Choix |
|---|---|
| Paquets | pnpm |
| Lint / format | Biome (TS), clippy + rustfmt (Rust) |
| Tests | Vitest (TS), `cargo test` (cœur Rust) |
| Distribution | `tauri build` → `.msi` ou `.exe` (NSIS). Plus tard `tauri-plugin-updater`. |
| Prérequis Windows | rustup (toolchain MSVC), Build Tools Visual Studio (C++), Node LTS. WebView2 est déjà là. |

---

## 3. Les trois architectures

La vraie question : **où vit la logique** (chrono, tâches, commit de minuit) ?
`★ LOGIQUE` marque la couche qui la porte.

### A. Tout en TypeScript

```
┌─────────────────────────────────────────┐
│ Webview · TypeScript         ★ LOGIQUE  │
│ chrono · segments · tâches              │
│ commit de minuit · historique · thèmes  │
└────────────────────┬────────────────────┘
                     │ invoke / plugins
┌────────────────────▼────────────────────┐
│ Rust · Tauri                            │
│ fenêtre, mode mini, plugins officiels   │
└────────────────────┬────────────────────┘
                     ▼
            SQLite (tauri-plugin-sql)
```

| Pour | Contre |
|---|---|
| Démarrage le plus rapide | Le chrono vit dans la webview : Windows ralentit ses timers quand la fenêtre est cachée |
| Presque pas de Rust | Minuit peu fiable si la fenêtre dort ou si le PC sort de veille |
| Rechargement instantané partout | Une 2ᵉ fenêtre (mini) = un 2ᵉ état à synchroniser à la main |

**Pour toi si** tu veux un prototype qui tourne en un week-end.

### B. Cœur Rust, interface TS (recommandée)

```
┌─────────────────────────────────────────┐
│ Webview · TypeScript                    │
│ vues · animations · état d'affichage    │
└────────────────────┬────────────────────┘
                     │ ↓ commandes typées   ↑ événements
┌────────────────────▼────────────────────┐
│ Rust · cœur                  ★ LOGIQUE  │
│ chrono (machine à états) · tâches       │
│ planificateur de minuit · historique    │
│ fenêtres · tray · raccourcis            │
└────────────────────┬────────────────────┘
                     ▼
               SQLite (rusqlite)
```

| Pour | Contre |
|---|---|
| Une seule vérité : fenêtre principale, mini, tray et raccourcis voient le même chrono | Plus de code de liaison (commandes, événements) |
| Minuit fiable, même fenêtre cachée | Il faut apprendre un peu de Rust |
| Cœur testable avec `cargo test` | Recompilation Rust un peu plus lente |

**Pour toi si** tu veux une app solide qu'on peut faire grandir.

### C. Chaque module = un plugin Tauri

```
┌─────────────────────────────────────────┐
│ Coquille · TS + Rust                    │
│ assemble les plugins, layout            │
└────────────────────┬────────────────────┘
                     │ charge
     ┌───────────────┼───────────────┬───────────────┐
┌────▼─────┐   ┌─────▼────┐   ┌──────▼───┐   ┌───────▼──┐
│ timer    │   │ tasks    │   │ history  │   │ music    │   ★ LOGIQUE
│ crate +  │   │ crate +  │   │ crate +  │   │ crate +  │   (dans chaque plugin)
│ pkg npm  │   │ pkg npm  │   │ pkg npm  │   │ pkg npm  │
└──────────┘   └──────────┘   └──────────┘   └──────────┘
          SQLite : chaque plugin gère ses tables
```

| Pour | Contre |
|---|---|
| Modularité maximale : activer / retirer une fonctionnalité entière | Beaucoup de mise en place (workspace Cargo + pnpm, permissions par plugin) |
| Frontières strictes entre modules | Surdimensionné pour une app perso |
| Plugins réutilisables dans d'autres apps | Démarrage le plus lent |

**Pour toi si** l'app doit devenir une plateforme à plugins.

### Comparatif

| Critère | A · Tout TS | B · Cœur Rust | C · Plugins |
|---|:---:|:---:|:---:|
| Mise en route rapide | ●●●●● | ●●●○○ | ●○○○○ |
| Chrono et minuit fiables (veille, crash, fenêtre cachée) | ●●○○○ | ●●●●● | ●●●●● |
| Mini, tray et raccourcis sur le même état | ●●○○○ | ●●●●● | ●●●●● |
| Modularité | ●●●○○ | ●●●●○ | ●●●●● |
| Peu de Rust à écrire | ●●●●● | ●●●○○ | ●○○○○ |
| Cœur testable sans interface | ●●●○○ | ●●●●● | ●●●●● |
| Prêt pour une musique native (audio Rust) | ●●○○○ | ●●●●○ | ●●●●● |

### Recommandation : B, découpée par fonctionnalité

Le chrono et le commit de minuit sont la colonne vertébrale de l'app. Ils doivent continuer à compter quand la fenêtre est cachée, en mode mini ou après une veille. Rust fait ça mieux que la webview.

Avec un dossier par fonctionnalité des deux côtés, on garde l'essentiel de la modularité de C sans sa lourdeur.

**Bonus :** mettre le cœur dans une crate séparée (`crates/study-core`) qui ne dépend d'aucune interface. Si tu passes un jour à GPUI ou autre, tu gardes tout le cœur tel quel (voir `TAURI_VS_GPUI.md`).

---

## 4. Trois autres décisions

### Framework d'interface

| | Pour | Contre |
|---|---|---|
| **Svelte 5** (si pas de préférence) | Très peu de code, transitions et réordonnancement animé intégrés, bundle léger | Écosystème plus petit que React |
| **React 19** | Le plus grand écosystème (dnd-kit, Motion), énormément de ressources | Plus verbeux ; un chrono qui tique chaque seconde demande d'éviter les re-rendus inutiles |
| **SolidJS** | Réactivité fine, idéale pour des chronos, syntaxe JSX | Petit écosystème |

Si tu connais déjà React, prends React : apprendre un framework en plus de Rust ne vaut pas le gain.

### Mode mini

| | Comment | Pour | Contre |
|---|---|---|---|
| **La fenêtre se transforme** (pour commencer) | `setSize(320×96)`, `setAlwaysOnTop(true)`, `setDecorations(false)`, zone `data-tauri-drag-region` | Un seul état, aucune synchro, marche avec A/B/C | Pas de grande fenêtre + mini en même temps |
| **Une 2ᵉ fenêtre dédiée** | Fenêtre « mini » séparée, la principale se cache ou reste ouverte | Tailles/positions indépendantes, les deux visibles | État partagé entre fenêtres : gratuit avec B, pénible avec A |

Extras : raccourci global (ex. `Ctrl+Alt+M`), fenêtre transparente + coins arrondis, opacité réglable, position mémorisée (`window-state`).

### Modèle de données

| | Principe | Avis |
|---|---|---|
| **Tâches + segments de temps** (recommandé) | Le temps n'est jamais un compteur : il se calcule à partir de segments `[début, fin]` | Simple, couvre chrono + sous-chronos + heatmap, robuste aux crashs |
| **Journal d'événements** | Chaque action est un événement, l'état en est déduit | Historique complet, rejouer une journée, annuler. Surdimensionné au début. |

---

## 5. Comment le temps est compté

On ne compte jamais les secondes une par une. On enregistre des **segments** `(début, fin, tâche)` et chaque chrono est une **somme calculée**.

Exemple : une session de 13 h 30 à 16 h 00.

```
Heure       13:30       14:00       14:30       15:00       15:30       16:00
            |           |           |           |           |           |
Principal   ███████████████████████·······██████████████████████████████▶ maintenant
Par tâche   [libre][----Anki------]       [Thermo-][-------Séries------]
            17:34  41:05                  23:40    52:18 (en cours)
                                   ↑ pause : non comptée
```

### Les formules

```
principal(jour) = Σ (fin ?? maintenant) − début   sur les segments du jour
sous_chrono(t)  = Σ (fin ?? maintenant) − début   sur les segments de la tâche t

Exemple : 17:34 + 41:05 + 23:40 + 52:18 = 2:14:37
```

- **Pas de dérive** : l'affichage recalcule `maintenant − début`. Même si la fenêtre est ralentie, le temps reste juste.
- **Crash ou coupure** : toutes les 30 s on note un « dernier signe de vie ». Au redémarrage, le segment ouvert est fermé à ce moment-là.
- **Un seul segment ouvert** à la fois, garanti par la base.

### Les états du chrono

```
            Démarrer                 Pause
 ┌────────┐ ───────► ┌─────────────┐ ──────► ┌──────────┐
 │ Arrêté │          │  En cours   │         │ En pause │
 └────────┘ ◄─────── │ (tâche X ou │ ◄────── └──────────┘
             Arrêter │ sans tâche) │ Reprendre
                     └──────┬──────┘
                            │ Changer de tâche / Tâche done
                            └──► ferme le segment, en ouvre un nouveau
                                 (le principal ne s'arrête pas)
```

- **Changer de tâche** : le segment ouvert se ferme, un nouveau s'ouvre sur l'autre tâche.
- **Tâche done** : la tâche est cochée, son segment se ferme. Aucune tâche suivante n'est lancée : le chrono principal continue, sans tâche.
- **Arrêter** : ferme le segment ouvert. Rien n'est perdu, la journée n'est figée qu'à minuit.

### Schéma de la base

```sql
lists    (id, name, position)
tasks    (id, list_id, title, position, status, created_at, done_at)
segments (id, task_id NULL, started_at, ended_at NULL)  -- task_id NULL = sans tâche
days     (date PRIMARY KEY, total_s, tasks_done, committed_at)  -- le « commit »
settings (key, value)
```

---

## 6. Le commit de minuit et la heatmap

### Déroulé

1. **Rust vérifie la date toutes les 30 s.** Plus fiable qu'un seul minuteur « dans 6 h », qui peut rater minuit après une mise en veille.
2. **La date a changé ?** Si un segment est ouvert, il est coupé à 23:59:59 et rouvert à 00:00:00 sur la même tâche. Une révision de 23 h 30 à 0 h 30 compte 30 min sur chaque jour.
3. **La veille est figée** dans `days` (total, tâches finies). C'est le « commit ».
4. **L'interface reçoit `day:committed`** et la heatmap se met à jour.
5. **Rattrapage au lancement** : tout jour qui a des segments mais pas de commit est figé. L'app peut donc être fermée à minuit.

### La heatmap

```
       nov.            déc.            janv.
lun.   ▒ ▓ ▒ · ▓ █ ▒ ▓ ▒ ▓ █ █ ▒ ▓ ...
       ░ ▓ ▒ ▓ ▒ ▓ ▒ ░ ▓ ▒ █ █ ▓ ▒
mer.   ▒ ▒ ▓ ▒ · ▓ ▒ ▓ ▒ ▓ █ ▓ ▓ ▒
       ▓ ▒ ▒ ▓ ▒ ▒ ▓ ▒ ▓ ▒ █ █ ▒ ▓
ven.   ▒ ▓ ░ ▒ ▓ ▒ ▒ ▓ ▒ ░ ▓ █ ▓ ▒
       ░ · ░ ▒ ░ · ░ ░ ▒ · ▒ ▓ ░ ░
       · ░ · · ░ ░ · · ░ · ░ ▒ · ·

       · 0 h    ░ peu    ▒    ▓    █ record
```

### Le dégradé

```
t       = (heures − min) / (max − min)     // 0 = jour le plus léger, 1 = record
couleur = mélange(couleur_min, couleur_max, t)   // en OKLCH pour un dégradé régulier
```

- Les deux couleurs extrêmes viennent du thème. En thème sombre, « beaucoup » devient plus lumineux au lieu de plus foncé, comme sur GitHub.
- Jours à 0 h : couleur « vide » à part.

À trancher plus tard :

| Échelle | Effet |
|---|---|
| Relative (min → max) | Simple, mais un nouveau record recolore tout l'historique |
| Fixe (0 → 12 h) | Les couleurs passées ne bougent jamais |
| Plafond au 95ᵉ centile | Un jour à 14 h n'écrase pas les autres |

---

## 7. Thèmes et fonds

Un thème = un fichier JSON. L'app le lit et pose des variables CSS. Aucun composant ne contient de couleur en dur, donc tout suit, heatmap comprise.

### Quatre couches empilées

```
┌────────────────────────────────────────────────────────┐
│ 4. Contenu    chrono, tâches, heatmap                  │  ← dessus
├────────────────────────────────────────────────────────┤
│ 3. Surfaces   cartes vitrées : translucide + flou      │
├────────────────────────────────────────────────────────┤
│ 2. Voile      assombrit / éclaircit le fond            │
├────────────────────────────────────────────────────────┤
│ 1. Fond       couleur · dégradé · image · vidéo · anim │  ← dessous
└────────────────────────────────────────────────────────┘
```

### Exemple de fichier

```json
{
  "id": "nuit-lofi",
  "name": "Nuit lofi",
  "mode": "dark",
  "colors": {
    "bg": "#10132A",
    "surface": "rgba(255,255,255,.06)",
    "text": "#EEF0FF",
    "muted": "#A5AAD2",
    "accent": "#FFB86B",
    "live": "#FF93A8",
    "heatMin": "#2B2F5C",
    "heatMax": "#FFB86B"
  },
  "background": { "type": "image", "src": "fonds/chambre-pluie.jpg", "blur": 6, "dim": 0.45 },
  "font": { "ui": "Instrument Sans", "digits": "JetBrains Mono" },
  "radius": 14
}
```

- Thèmes intégrés + dossier utilisateur : déposer un `.json` = nouveau thème, sans recompiler.
- Images et vidéos locales via le protocole asset de Tauri (`convertFileSrc`).
- Plus tard : éditeur de thème avec aperçu en direct, import / export.

---

## 8. Musique (futur, module séparé)

Coller un lien YouTube (vidéo ou playlist lofi) → miniature + titre + barre qui se remplit.

```
┌──────────────────────────────────────────────────────┐
│ ┌──────────┐  YOUTUBE · LIEN COLLÉ                   │
│ │ miniature│  Lofi : pluie sur la fenêtre      ( ❚❚ )│
│ │  16:9    │  ███████████░░░░░░░░░░░░░░░░░░          │
│ └──────────┘  0:42                          2:00     │
├──────────────────────────────────────────────────────┤
│ À suivre : Jazz café, 1 h · Playlist « Réviser » (24)│
└──────────────────────────────────────────────────────┘
```

### Trois façons de faire

| | Chemin | Pour | Contre |
|---|---|---|---|
| **Lecteur officiel YouTube** (recommandé) | lien → ID → IFrame Player API | Officiel, légal, gratuit. Donne durée, position, lecture/pause, playlists. | Le lecteur doit rester visible (200 × 200 px minimum selon les règles YouTube) : gênant en mode mini. Pubs possibles. À tester tôt : YouTube peut refuser l'intégration dans une page sans origine web classique. |
| **Comme les bots Discord** | lien → `yt-dlp` → flux audio → lecture Rust (`rodio`) | Audio seul, en arrière-plan, parfait en mode mini | Contraire aux conditions d'utilisation de YouTube. `yt-dlp` casse quand YouTube change. Un exécutable de plus à embarquer. |
| **Spotify** | Embed + iFrame API, ou Web Playback SDK | Événement de progression (position, durée) | Embed : morceaux complets seulement si connecté, sinon extraits de 30 s. SDK : Premium + OAuth obligatoires. |

Infos utiles :
- Miniature : `https://i.ytimg.com/vi/<ID>/hqdefault.jpg`
- Titre : oEmbed `https://www.youtube.com/oembed?url=<lien>&format=json` (sans clé d'API)
- Les lives lofi n'ont pas de durée → afficher « EN DIRECT » au lieu de la barre.

### Une interface commune pour toutes les sources

```ts
interface MusicSource {
  id: 'youtube' | 'spotify' | 'local';
  canHandle(url: string): boolean;
  load(url: string): Promise<TrackMeta>;  // titre, miniature, durée (null = live)
  play(): void;
  pause(): void;
  seek(seconds: number): void;
  onProgress(cb: (pos: number, duration: number | null) => void): () => void;
}
```

Ajouter Spotify ou des fichiers locaux = une nouvelle classe. Le reste ne bouge pas.

---

## 9. Structure du projet

```
study-tracker/
├─ crates/
│  └─ study-core/          # logique pure : segments, tâches, minuit, SQLite (aucune dépendance UI)
├─ src/                    # interface TypeScript
│  ├─ app/                 # layouts « complet » et « mini », emplacements
│  ├─ core/                # registre de modules, bus d'événements, client IPC
│  ├─ features/
│  │  ├─ timer/            # chrono principal + sous-chronos
│  │  ├─ tasks/            # listes, glisser-déposer, tâche active
│  │  ├─ history/          # heatmap, stats
│  │  ├─ mini/             # mode mini
│  │  ├─ theme/            # thèmes, fonds
│  │  └─ music/            # (futur)
│  ├─ ui/                  # Button, Card, Icon…
│  └─ bindings.ts          # généré depuis Rust (tauri-specta)
├─ src-tauri/              # Rust côté Tauri : commandes, fenêtres, tray
│  ├─ src/
│  │  ├─ lib.rs            # assemble modules, plugins, tray
│  │  ├─ commands/         # fines couches qui appellent study-core
│  │  └─ window/           # mode mini, raccourcis
│  ├─ capabilities/        # permissions Tauri
│  └─ tauri.conf.json
├─ themes/                 # thèmes intégrés (.json)
└─ docs/
```

### Le contrat d'un module (côté TS)

```ts
export interface AppModule {
  id: string;
  slots?: Partial<Record<'main' | 'sidebar' | 'footer' | 'mini', Component>>;  // où il s'affiche
  settings?: SettingsSchema;
  init?(ctx: AppContext): void | Promise<void>;
}

// app/modules.ts
export const modules = [
  timer, tasks, history, theme, mini,
  // music,  ← une ligne pour l'activer
];
```

Côté Rust, chaque domaine suit le même découpage : `commands.rs` (ce que TS peut appeler), `service.rs` (logique pure, testée), `repo.rs` (SQL). Événements nommés par domaine : `timer:changed`, `tasks:changed`, `day:committed`.

---

## 10. Roadmap

Chaque phase se termine par une app qui marche. Les variables de thème sont posées dès la phase 0.

| Phase | Contenu | Fini quand |
|---|---|---|
| **0 · Fondations** | Tauri 2 + Vite + TS, dossiers par module, variables de thème, SQLite + migrations, types générés | La fenêtre s'ouvre, écrit et relit en base |
| **1 · Chrono** | Segments, démarrer / pause / arrêter, affichage sans dérive, reprise après crash | Fermer l'app 10 min puis la rouvrir affiche le bon temps |
| **2 · Tâches** | Listes, ajout / édition / suppression, glisser-déposer, tâche active, done | Changer de tâche ne fait jamais sauter le chrono principal |
| **3 · Mini** | Fenêtre compacte au premier plan, raccourci global, tray | Pause et done marchent depuis le mini |
| **4 · Historique** | Planificateur de minuit, rattrapage, heatmap + dégradé | Une session 23 h 30 → 0 h 30 compte 30 min sur chaque jour |
| **5 · Thèmes** | Sélecteur, thèmes JSON utilisateur, image / vidéo de fond | Un `.json` déposé apparaît sans recompiler |
| **6 · Musique** (futur) | Prototype YouTube dans Tauri, puis `MusicSource`, puis playlists | Une playlist lofi joue avec miniature, durée et barre |

Ensuite, au choix : stats par matière, objectif du jour, pomodoro, export CSV, mises à jour automatiques.

---

## 11. Ce que j'ai compris / à trancher

**Compris :**
- Le chrono principal compte tout le temps d'étude du jour, avec ou sans tâche active.
- Une seule tâche active à la fois.
- La journée se fige à minuit même si l'app est fermée (rattrapage au lancement).

**À trancher :**
- [x] Interface : **Tauri, architecture B, Svelte 5** (cœur dans `crates/study-core`)
- [x] Sous-chrono : total de la tâche sur tous les jours *(choix provisoire, à revoir)*
- [x] Après « done » : ne pas enchaîner. Le chrono principal continue.
- [x] Pas de section « temps libre » : le temps sans tâche compte dans le chrono principal, mais n'est jamais affiché à part.
- [ ] Bascule de journée : minuit strict, ou réglable (ex. 4 h du matin) ?
- [ ] Échelle de la heatmap : relative, fixe ou plafonnée ?
