// Lecteur de musique de l'app.
// - Les listes (« Mes sons » et les playlists) sont enregistrées par Rust.
// - La lecture passe par le lecteur officiel de la source (YouTube ou Spotify), créé au
//   premier besoin dans un cadre invisible (MusicHost) ; l'app affiche ses propres
//   commandes : miniature, temps, barre, volume.
import { api } from './api';
import {
  fetchLinkInfo,
  linkError,
  parseLink,
  refOf,
  sourceOf,
  type Engine,
  type EngineListener,
  type Source,
} from './music';
import { isSingle, PREVIEW_MAX_MS, SpotifyEngine } from './spotify';
import type { Music, PlaylistView, SearchResult, TrackView } from './types';
import { NOT_EMBEDDABLE, YouTubeEngine } from './youtube';

const TICK_MS = 250; // le temps affiché avance entre deux nouvelles du lecteur
const SKIP_AFTER_ERROR_MS = 1500; // son illisible : on passe au suivant après ce délai
const RESTART_THRESHOLD_MS = 3000; // « précédent » après 3 s : revient au début du son
const LOAD_TIMEOUT_MS = 20_000; // la lecture ne démarre toujours pas : on le signale
const TRACK_KEY = 'player-track'; // dernier son joué, retenu sur cet ordinateur
const LIST_KEY = 'player-list'; // liste affichée, retenue sur cet ordinateur
const VOLUME_KEY = 'player-level'; // position du curseur de volume, retenue sur cet ordinateur
const OLD_VOLUME_KEY = 'player-volume'; // ancien réglage : le volume YouTube lui-même
const DEFAULT_VOLUME = 35; // position de départ du curseur (≈ 12 % du volume YouTube)
const WHEEL_STEP = 5; // un cran de molette sur le volume

type Status = 'idle' | 'loading' | 'playing' | 'paused';
/** Une liste : l'id d'une playlist, ou null pour « Mes sons ». */
export type ListId = number | null;

function message(error: unknown): string {
  return typeof error === 'string' ? error : error instanceof Error ? error.message : String(error);
}

const clampPercent = (value: number) => Math.max(0, Math.min(100, Math.round(value)));

/**
 * Volume envoyé à la source pour une position du curseur (0 à 100).
 * L'oreille entend le volume de façon logarithmique : avec un curseur linéaire,
 * tout se joue dans les premiers pixels. Au carré, le curseur est plus fin quand
 * c'est doux (moitié du curseur = 25 % du volume YouTube).
 */
export function outputVolume(level: number): number {
  return level <= 0 ? 0 : Math.max(1, Math.round((level * level) / 100));
}

function loadVolume(): number {
  try {
    const saved = localStorage.getItem(VOLUME_KEY);
    if (saved !== null && Number.isFinite(Number(saved))) return clampPercent(Number(saved));
    // Réglage d'avant le curseur progressif : même volume entendu, nouvelle position.
    const old = localStorage.getItem(OLD_VOLUME_KEY);
    if (old !== null && Number.isFinite(Number(old))) return clampPercent(Math.sqrt(Number(old) * 100));
  } catch {
    // stockage indisponible : volume de départ
  }
  return DEFAULT_VOLUME;
}

function loadId(key: string): number | null {
  try {
    const id = Number(localStorage.getItem(key));
    return Number.isInteger(id) && id > 0 ? id : null;
  } catch {
    return null;
  }
}

function saveId(key: string, id: number | null) {
  try {
    if (id === null) localStorage.removeItem(key);
    else localStorage.setItem(key, String(id));
  } catch {
    // stockage indisponible : oublié au prochain lancement
  }
}

class Player {
  playlists = $state<PlaylistView[]>([]);
  /** Les sons de toutes les listes. */
  tracks = $state<TrackView[]>([]);
  /** Liste affichée dans l'onglet : c'est là que s'ajoutent les sons collés. */
  listId = $state<ListId>(loadId(LIST_KEY));
  /** Son du lecteur (en cours, en pause, ou le dernier joué). */
  currentId = $state<number | null>(loadId(TRACK_KEY));
  status = $state<Status>('idle');
  timeMs = $state(0);
  /** 0 tant que la durée n'est pas connue. */
  durationMs = $state(0);
  /** Un direct : pas de durée, pas de barre. */
  live = $state(false);
  /** Spotify sans compte connecté : seulement un extrait de 30 s. */
  preview = $state(false);
  /** Erreur de lecture du son affiché. */
  error = $state<string | null>(null);
  /** Erreur lors d'un ajout ou d'un changement de playlist. */
  addError = $state<string | null>(null);
  adding = $state(false);
  /** Résultats de la recherche YouTube (null : pas de recherche affichée). */
  results = $state<SearchResult[] | null>(null);
  /** Texte de la recherche affichée (ou en cours). */
  searchQuery = $state('');
  searching = $state(false);
  /** Vidéos trouvées que YouTube refuse de lire dans l'app : grisées dans les résultats. */
  blocked = $state<Record<string, boolean>>({});
  /** Position du curseur de volume : 0 (coupé) à 100. La source reçoit `outputVolume(volume)`. */
  volume = $state(loadVolume());

  current = $derived(this.tracks.find((track) => track.id === this.currentId) ?? null);
  /** La playlist affichée, ou null pour « Mes sons ». */
  list = $derived(this.playlists.find((playlist) => playlist.id === this.listId) ?? null);
  /** Sons de la liste affichée. */
  listTracks = $derived(this.tracks.filter((track) => track.playlistId === this.listId));
  /** Son montré par le lecteur : celui en cours, sinon le premier de la liste affichée. */
  shown = $derived(this.current ?? this.listTracks[0] ?? null);
  /** Lecture en cours ou demandée (chargement). */
  playing = $derived(this.status === 'playing' || this.status === 'loading');
  /** Le volume du son montré se règle-t-il depuis l'app ? (Spotify : non.) */
  canSetVolume = $derived(!this.shown || sourceOf(this.shown.uri) !== 'spotify');

  private volumeBeforeMute = this.volume > 0 ? this.volume : DEFAULT_VOLUME;
  private host: HTMLElement | null = null;
  private engines: Partial<Record<Source, Engine>> = {};
  /** Lecteur du son chargé. */
  private active: Engine | null = null;
  private loadedTrackId: number | null = null;
  /** L'utilisateur veut que ça joue (sert à ignorer un démarrage arrivé après une pause). */
  private wantPlay = false;
  /** Sons illisibles pendant cette session : sautés automatiquement. */
  private failed = new Set<number>();
  /** Dernière position donnée par le lecteur, et quand : le temps affiché part de là. */
  private anchorMs = 0;
  private anchorAt = 0;
  private loadTimer = 0;
  private learning: number | null = null;
  private started = false;
  /** Numéro de la dernière recherche : la réponse d'une recherche dépassée est ignorée. */
  private searchSeq = 0;

  /** Cadre (invisible) où les lecteurs des sources seront créés. */
  attach(host: HTMLElement) {
    this.host = host;
  }

  async init() {
    if (this.started) return;
    this.started = true;
    try {
      this.applyMusic(await api.getMusic());
    } catch (error) {
      this.addError = message(error);
    }
    if (this.listId !== null && !this.list) this.selectList(null);
    if (this.currentId !== null && !this.current) this.setCurrent(null);
    this.durationMs = this.current?.durationMs ?? 0;
    setInterval(() => this.tick(), TICK_MS);
    await api.onSpotifyLoginClosed(() => this.afterSpotifyLogin());
  }

  // ---------- Listes ----------

  /** Change la liste affichée (« Mes sons » avec null). La lecture continue. */
  selectList = (id: ListId) => {
    this.listId = id;
    this.addError = null;
    saveId(LIST_KEY, id);
  };

  /** Crée une playlist vide et l'affiche. */
  createPlaylist = async (name: string): Promise<boolean> => {
    const before = new Set(this.playlists.map((playlist) => playlist.id));
    if (!(await this.change(api.createPlaylist(name)))) return false;
    const created = this.playlists.find((playlist) => !before.has(playlist.id));
    if (created) this.selectList(created.id);
    return true;
  };

  renamePlaylist = (id: number, name: string) => this.change(api.renamePlaylist(id, name));

  /** Supprime une playlist et ses sons. */
  deletePlaylist = async (id: number) => {
    const playingIt = this.current?.playlistId === id;
    if (!(await this.change(api.deletePlaylist(id)))) return;
    if (playingIt) {
      this.stop();
      this.setCurrent(null);
    }
    if (this.listId === id) this.selectList(null);
  };

  /** Lit une liste depuis son premier son. */
  playList = (id: ListId) => {
    const first = this.tracks.find((track) => track.playlistId === id);
    if (first) this.playTrack(first.id);
  };

  // ---------- Sons ----------

  /** Ajoute un lien YouTube ou Spotify à la liste affichée. Vrai s'il a été ajouté. */
  add = async (link: string): Promise<boolean> => {
    this.addError = null;
    const uri = parseLink(link);
    if (!uri) {
      this.addError = linkError(link);
      return false;
    }
    if (this.listTracks.some((track) => track.uri === uri)) {
      this.addError = 'Ce son est déjà dans cette liste.';
      return false;
    }
    return (await this.addUri(uri)) !== null;
  };

  /** Cherche des vidéos YouTube : elles s'affichent dans `results`. */
  search = async (query: string) => {
    const text = query.trim();
    if (!text) return;
    const seq = ++this.searchSeq;
    this.addError = null;
    this.searchQuery = text;
    this.searching = true;
    try {
      const results = await api.searchYouTube(text);
      if (seq === this.searchSeq) this.results = results;
    } catch (error) {
      if (seq !== this.searchSeq) return;
      this.results = null;
      this.addError = message(error);
    } finally {
      if (seq === this.searchSeq) this.searching = false;
    }
  };

  /** Ferme les résultats de la recherche (et oublie une recherche en cours). */
  closeSearch = () => {
    this.searchSeq++;
    this.results = null;
    this.searchQuery = '';
    this.searching = false;
  };

  /** Ajoute une vidéo trouvée à la liste affichée, et la lance. Déjà dans la liste : la lance.
   *  Vrai si elle est lancée. */
  playFound = async (result: SearchResult): Promise<boolean> => {
    this.addError = null;
    const uri = `youtube:${result.videoId}`;
    const id =
      this.listTracks.find((track) => track.uri === uri)?.id ?? (await this.addUri(uri));
    if (id === null) {
      if (this.addError === NOT_EMBEDDABLE) this.blocked[result.videoId] = true;
      return false;
    }
    this.closeSearch();
    this.playTrack(id);
    return true;
  };

  remove = async (id: number) => {
    const wasCurrent = id === this.currentId;
    const wasPlaying = wasCurrent && this.playing;
    const next = wasCurrent ? this.neighbour(1) : null;
    if (!(await this.change(api.deleteTrack(id)))) return;
    this.failed.delete(id);
    if (!wasCurrent) return;
    if (wasPlaying && next !== null && next !== id) {
      this.playTrack(next);
    } else {
      this.stop();
      this.setCurrent(null);
    }
  };

  /** Range les sons d'une liste dans l'ordre de `ids`. Montré tout de suite, puis enregistré.
   *  « Suivant » et « Précédent » suivent ce nouvel ordre. */
  reorder = async (listId: ListId, ids: number[]) => {
    const own = this.tracks.filter((track) => track.playlistId === listId);
    const byId = new Map(own.map((track) => [track.id, track]));
    const ordered = ids.map((id) => byId.get(id)).filter((track) => track !== undefined);
    const rest = own.filter((track) => !ordered.includes(track));
    this.tracks = [
      ...this.tracks.filter((track) => track.playlistId !== listId),
      ...ordered,
      ...rest,
    ];
    if (await this.change(api.reorderTracks(listId, ids))) return;
    // Pas enregistré : on remet l'ordre d'avant.
    try {
      this.applyMusic(await api.getMusic());
    } catch {
      // l'erreur est déjà affichée
    }
  };

  // ---------- Lecture ----------

  playTrack = async (id: number) => {
    const track = this.tracks.find((t) => t.id === id);
    if (!track) return;
    this.setCurrent(id);
    this.error = null;
    this.setTime(0);
    this.durationMs = track.durationMs ?? 0;
    this.live = false;
    this.preview = false;
    this.status = 'loading';
    this.wantPlay = true;

    const engine = this.engine(sourceOf(track.uri));
    if (!engine) {
      this.status = 'idle';
      this.error = 'Lecteur indisponible.';
      return;
    }
    if (this.active && this.active !== engine) this.active.stop();
    this.active = engine;
    this.loadedTrackId = id;
    engine.setVolume(outputVolume(this.volume));
    this.watchLoading(id);
    try {
      await engine.load(refOf(track.uri));
    } catch (error) {
      if (this.currentId !== id) return;
      clearTimeout(this.loadTimer);
      this.status = 'idle';
      this.error = message(error);
    }
  };

  /** Lecture / pause. Sans son en cours, lance celui montré par le lecteur. */
  toggle = () => {
    if (this.playing) {
      this.wantPlay = false;
      clearTimeout(this.loadTimer);
      this.active?.pause();
      this.status = 'paused';
      return;
    }
    const track = this.shown;
    if (!track) return;
    if (this.active && this.loadedTrackId === track.id && !this.error) {
      this.wantPlay = true;
      this.active.play();
      this.status = 'loading';
      this.watchLoading(track.id);
    } else {
      this.playTrack(track.id);
    }
  };

  next = () => {
    const id = this.neighbour(1);
    if (id !== null) this.playTrack(id);
  };

  /** Après 3 s de lecture : revient au début. Sinon : son précédent. */
  previous = () => {
    if (this.timeMs > RESTART_THRESHOLD_MS && this.isLoaded()) {
      this.seekTo(0);
      return;
    }
    const id = this.neighbour(-1);
    if (id !== null) this.playTrack(id);
  };

  /** Va à une position du son (0 = début, 1 = fin). */
  seek = (fraction: number) => {
    if (!this.isLoaded() || this.durationMs <= 0) return;
    this.seekTo(Math.max(0, Math.min(1, fraction)) * this.durationMs);
  };

  /** Avance ou recule de quelques secondes (flèches du clavier sur la barre). */
  skipBy = (deltaMs: number) => {
    if (!this.isLoaded() || this.durationMs <= 0) return;
    this.seekTo(Math.max(0, Math.min(this.durationMs, this.timeMs + deltaMs)));
  };

  // ---------- Volume ----------

  /** Curseur de volume, de 0 (coupé) à 100. Retenu pour les prochaines lectures. */
  setVolume = (value: number) => {
    const volume = clampPercent(value);
    this.volume = volume;
    if (volume > 0) this.volumeBeforeMute = volume;
    for (const engine of Object.values(this.engines)) engine.setVolume(outputVolume(volume));
    try {
      localStorage.setItem(VOLUME_KEY, String(volume));
    } catch {
      // stockage indisponible : le volume sera oublié au prochain lancement
    }
  };

  /** Coupe le son, ou le remet au volume d'avant. */
  toggleMute = () => this.setVolume(this.volume > 0 ? 0 : this.volumeBeforeMute);

  /** Molette : monte (vers le haut) ou baisse le volume d'un cran. */
  wheelVolume = (event: WheelEvent) => {
    if (event.deltaY === 0 || !this.canSetVolume) return;
    this.setVolume(this.volume + (event.deltaY < 0 ? WHEEL_STEP : -WHEEL_STEP));
  };

  // ---------- Spotify ----------

  /** Connexion à Spotify dans une fenêtre à part (titres en entier au lieu d'extraits). */
  openSpotifyLogin = async () => {
    try {
      await api.openSpotifyLogin();
    } catch (error) {
      this.error = message(error);
    }
  };

  /** Fenêtre de connexion fermée : le lecteur Spotify est recréé pour profiter du compte. */
  private afterSpotifyLogin() {
    const spotify = this.engines.spotify;
    if (!spotify) return;
    const wasPlaying = this.active === spotify && this.playing;
    spotify.reset();
    if (this.active === spotify) this.loadedTrackId = null;
    if (wasPlaying && this.currentId !== null) this.playTrack(this.currentId);
    else if (this.active === spotify) this.status = this.current ? 'paused' : 'idle';
  }

  // ---------- Interne ----------

  /** Demande le titre du son à sa source (ce qui vérifie qu'il est lisible), puis l'ajoute
   *  à la liste affichée. Renvoie son id, ou null (erreur dans `addError`). */
  private async addUri(uri: string): Promise<number | null> {
    const listId = this.listId;
    this.adding = true;
    try {
      const info = await fetchLinkInfo(uri);
      const added = await this.change(
        api.addTrack(listId, uri, info.title, info.author, info.thumbnailUrl),
      );
      if (!added) return null;
      const track = this.tracks.find((t) => t.playlistId === listId && t.uri === uri);
      return track?.id ?? null;
    } catch (error) {
      this.addError = message(error);
      return null;
    } finally {
      this.adding = false;
    }
  }

  /** Applique un changement de la musique ; en cas d'échec, montre l'erreur et renvoie faux. */
  private async change(request: Promise<Music>): Promise<boolean> {
    try {
      this.applyMusic(await request);
      return true;
    } catch (error) {
      this.addError = message(error);
      return false;
    }
  }

  private applyMusic(music: Music) {
    this.playlists = music.playlists;
    this.tracks = music.tracks;
  }

  private setCurrent(id: number | null) {
    this.currentId = id;
    saveId(TRACK_KEY, id);
  }

  /** Lecteur d'une source, créé au premier besoin dans son propre cadre. */
  private engine(source: Source): Engine | null {
    if (!this.host) return null;
    let engine = this.engines[source];
    if (!engine) {
      const container = document.createElement('div');
      this.host.append(container);
      engine =
        source === 'spotify'
          ? new SpotifyEngine(container, this.listener)
          : new YouTubeEngine(container, this.listener);
      this.engines[source] = engine;
    }
    return engine;
  }

  private isLoaded() {
    return this.active !== null && this.currentId !== null && this.loadedTrackId === this.currentId;
  }

  private seekTo(ms: number) {
    this.active?.seekTo(ms);
    this.setTime(ms);
  }

  private setTime(ms: number) {
    this.timeMs = ms;
    this.anchorMs = ms;
    this.anchorAt = Date.now();
  }

  /** Entre deux nouvelles du lecteur (Spotify : une par seconde), le temps avance tout seul. */
  private tick() {
    if (this.status !== 'playing') return;
    const time = this.anchorMs + (Date.now() - this.anchorAt);
    this.timeMs = this.durationMs > 0 ? Math.min(time, this.durationMs) : time;
  }

  private stop() {
    this.wantPlay = false;
    clearTimeout(this.loadTimer);
    this.active?.stop();
    this.loadedTrackId = null;
    this.status = 'idle';
    this.setTime(0);
    this.durationMs = 0;
    this.live = false;
    this.preview = false;
    this.error = null;
  }

  /** Son voisin dans la liste du son en cours (en boucle), illisibles sautés si demandé. */
  private neighbour(direction: 1 | -1, skipFailed = false): number | null {
    const listId = this.current ? this.current.playlistId : this.listId;
    const list = this.tracks.filter((track) => track.playlistId === listId);
    const index = list.findIndex((track) => track.id === this.currentId);
    for (let step = 1; step <= list.length; step++) {
      const candidate = list[(((index + direction * step) % list.length) + list.length) % list.length];
      if (!skipFailed || !this.failed.has(candidate.id)) return candidate.id;
    }
    return null;
  }

  /** La lecture ne démarre pas au bout d'un moment : on le dit, et on passe au suivant. */
  private watchLoading(id: number) {
    clearTimeout(this.loadTimer);
    this.loadTimer = window.setTimeout(() => {
      if (this.currentId === id && this.status === 'loading') {
        this.fail('La lecture ne démarre pas (connexion internet ? contenu indisponible ?).');
      }
    }, LOAD_TIMEOUT_MS);
  }

  private fail(text: string) {
    const track = this.current;
    clearTimeout(this.loadTimer);
    this.error = text;
    this.status = 'paused';
    this.wantPlay = false;
    if (!track) return;
    this.failed.add(track.id);
    const next = this.neighbour(1, true);
    if (next === null) return; // plus rien de lisible
    setTimeout(() => {
      if (this.currentId === track.id && this.error) this.playTrack(next);
    }, SKIP_AFTER_ERROR_MS);
  }

  /** Enregistre la durée d'un son la première fois qu'elle est connue. */
  private async learnDuration() {
    const track = this.current;
    if (!track || track.durationMs !== null || this.learning === track.id) return;
    if (this.live || this.preview || this.durationMs <= 0) return;
    // Spotify : la durée d'un album ou d'une playlist n'est que celle du titre en cours.
    if (sourceOf(track.uri) === 'spotify' && !isSingle(track.uri)) return;
    this.learning = track.id;
    await this.change(api.setTrackDuration(track.id, Math.round(this.durationMs)));
  }

  /** Ce que signalent les lecteurs des sources (seul celui du son chargé compte). */
  private listener: EngineListener = {
    onPlaying: (engine) => {
      if (engine !== this.active) return;
      if (!this.wantPlay) {
        engine.pause(); // démarrage arrivé après une pause demandée
        return;
      }
      if (this.status !== 'playing') {
        this.status = 'playing';
        this.error = null;
        clearTimeout(this.loadTimer);
      }
    },
    onPaused: (engine) => {
      if (engine !== this.active) return;
      if (this.status === 'loading' && this.wantPlay) return; // pas encore démarré
      this.status = 'paused';
    },
    onBuffering: (engine) => {
      if (engine === this.active && this.status !== 'playing') this.status = 'loading';
    },
    onEnded: (engine) => {
      if (engine !== this.active) return;
      this.setTime(this.durationMs);
      this.next(); // la liste tourne en boucle
    },
    onTime: (engine, timeMs, durationMs, live) => {
      if (engine !== this.active) return;
      this.setTime(timeMs);
      if (durationMs > 0) this.durationMs = durationMs;
      this.live = live;
      const track = this.current;
      this.preview =
        !!track &&
        sourceOf(track.uri) === 'spotify' &&
        durationMs > 0 &&
        durationMs <= PREVIEW_MAX_MS;
      this.learnDuration();
    },
    onError: (engine, text) => {
      if (engine === this.active) this.fail(text);
    },
  };
}

export const player = new Player();
