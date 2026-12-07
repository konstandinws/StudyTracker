# Releases et mises à jour automatiques

## Principe

```
ton PC                             GitHub (repo StudyTracker, public)        app installée
──────                             ──────────────────────────────────        ─────────────
npm version patch                                                            au démarrage
git push --follow-tags  ──tag v*──▶ GitHub Actions (release.yml)             (puis toutes les 6 h) :
                                    tests, build NSIS signé + latest.json    lit latest.json
                                    = release vX.Y.Z ────────────────────▶   « Version 0.2.0 disponible »
                                                                             [Mettre à jour] → télécharge,
                                                                             pause le chrono, installe,
                                                                             relance l'app
```

Le repo est public : l'app lit directement ses releases, sans token.

## Où c'est dans le code

| Fichier | Rôle |
|---|---|
| `.github/workflows/release.yml` | pipeline : tag `v*` → tests → build signé → release GitHub |
| `src-tauri/tauri.conf.json` | `version` lue dans `package.json` ; installeur NSIS seul ; `plugins.updater` : clé publique + adresse de `latest.json` |
| `src-tauri/src/lib.rs` | enregistre `tauri-plugin-updater` |
| `src-tauri/capabilities/default.json` | `updater:default` : l'interface peut vérifier, télécharger, installer |
| `src/lib/updater.svelte.ts` | vérification (pas en dev), téléchargement, pause du chrono, installation |
| `src/components/UpdateBanner.svelte` | bandeau sous les onglets (grande fenêtre seulement) |

Adresse lue par l'app :
`https://github.com/konstandinws/StudyTracker/releases/latest/download/latest.json`

## Clé de signature

L'app n'installe qu'une mise à jour signée par la clé dont la partie publique est dans
`tauri.conf.json`. Elle a été générée dans `C:\Users\Konstantinos\.tauri\` (hors du repo) :

```
study-tracker.key           clé privée (chiffrée)     → secret TAURI_SIGNING_PRIVATE_KEY
study-tracker.key.password  son mot de passe          → secret TAURI_SIGNING_PRIVATE_KEY_PASSWORD
study-tracker.key.pub       clé publique              → déjà dans tauri.conf.json
```

**Sauvegarde ces fichiers** (gestionnaire de mots de passe, clé USB…) et ne les commite
jamais. Si la clé est perdue après la première release, les apps déjà installées ne
pourront plus se mettre à jour : il faudra réinstaller à la main.

## À faire une seule fois (sur GitHub)

1. Passer le repo en public : Settings → General → Danger Zone → Change visibility.
2. Ajouter les secrets (Settings → Secrets and variables → Actions → New repository secret) :

   | Nom | Valeur |
   |---|---|
   | `TAURI_SIGNING_PRIVATE_KEY` | tout le contenu de `study-tracker.key` |
   | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | le contenu de `study-tracker.key.password` |

   Le token qui crée la release (`GITHUB_TOKEN`) est fourni par GitHub Actions : rien à créer.

## Faire une release

```bash
npm version patch          # 0.1.0 → 0.1.1 : commit + tag v0.1.1 (ou minor / major)
git push --follow-tags     # lance la pipeline (onglet Actions du repo)
```

La pipeline vérifie que le tag = la version de `package.json`, lance les tests
(`cargo test -p study-core`, `npm run check`), build, puis publie la release avec la liste
des commits depuis la release précédente.

Les apps installées la voient au démarrage suivant (ou dans les 6 h).

## Bon à savoir

- **Premier install** : télécharger le `…_x64-setup.exe` de la dernière release (onglet
  Releases du repo). Windows affiche un avertissement SmartScreen (installeur non signé
  Authenticode) : « Informations complémentaires » → « Exécuter quand même ». Les mises à
  jour, elles, passent sans avertissement.
- Une app lancée depuis `target/release` ou installée **avant** cette version ne se mettra
  pas à jour seule : installe une fois le `setup.exe` de la première release. Tes données
  (`%APPDATA%\com.studytracker.desktop`) ne bougent pas.
- La version vient de `package.json` uniquement. `Cargo.toml` garde `0.1.0`, ce n'est pas
  utilisé pour les mises à jour.
- Tester une mise à jour : publier `v0.1.1`, l'installer, puis publier `v0.1.2` ;
  le bandeau doit apparaître au redémarrage de l'app.
