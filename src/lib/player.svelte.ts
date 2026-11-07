// Lecteur de la playlist. La liste est enregistrée par Rust ; la lecture passe par le
// lecteur officiel YouTube, créé au premier « play » dans un cadre invisible (YouTubeHost),
// et l'interface affiche ses propres commandes : miniature, temps, barre.
import { api } from './api';
import type { TrackView } from './types';
import {
  fetchVideoInfo,
  loadYouTubeApi,
  parseVideoId,
  playerErrorText,
  YT_STATE,
  type YTPlayer,
} from './youtube';

const POLL_MS = 250; // fréquence de mise à jour du temps affiché
const SKIP_AFTER_ERROR_MS = 1500; // vidéo illisible : on passe à la suivante après ce délai
const RESTART_THRESHOLD_MS = 3000; // « précédent » après 3 s : revient au début de la vidéo
const STORAGE_KEY = 'player-track'; // dernière vidéo jouée, retenue sur cet ordinateur
const VOLUME_KEY = 'player-level'; // position du curseur de volume, retenue sur cet ordinateur
const OLD_VOLUME_KEY = 'player-volume'; // ancien réglage : le volume YouTube lui-même
const DEFAULT_VOLUME = 35; // position de départ du curseur (≈ 12 % du volume YouTube)
const WHEEL_STEP = 5; // un cran de molette sur le volume

type Status = 'idle' | 'loading' | 'playing' | 'paused';

function message(error: unknown): string {
  return typeof error === 'string' ? error : error instanceof Error ? error.message : String(error);
}

const clampPercent = (value: number) => Math.max(0, Math.min(100, Math.round(value)));

/**
 * Volume envoyé à YouTube pour une position du curseur (0 à 100).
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

function loadCurrentId(): number | null {
  try {
    const id = Number(localStorage.getItem(STORAGE_KEY));
    return Number.isInteger(id) && id > 0 ? id : null;
  } catch {
    return null;
  }
}

class Player {
  tracks = $state<TrackView[]>([]);
  /** Vidéo affichée dans le lecteur (en cours, en pause, ou la dernière jouée). */
  currentId = $state<number | null>(loadCurrentId());
  status = $state<Status>('idle');
  timeMs = $state(0);
  /** 0 tant que la durée n'est pas connue. */
  durationMs = $state(0);
  /** La vidéo est un direct : pas de durée, pas de barre. */
  live = $state(false);
  /** Erreur de lecture de la vidéo affichée. */
  error = $state<string | null>(null);
  /** Erreur lors d'un ajout (lien invalide, vidéo privée…). */
  addError = $state<string | null>(null);
  adding = $state(false);
  /** Position du curseur de volume : 0 (coupé) à 100. YouTube reçoit `outputVolume(volume)`. */
  volume = $state(loadVolume());
  /** Volume à remettre quand on réactive le son. */
  private volumeBeforeMute = this.volume > 0 ? this.volume : DEFAULT_VOLUME;

  current = $derived(this.tracks.find((track) => track.id === this.currentId) ?? null);
  /** Lecture en cours ou demandée (chargement). */
  playing = $derived(this.status === 'playing' || this.status === 'loading');

  private host: HTMLElement | null = null;
  private yt: YTPlayer | null = null;
  private creating: Promise<void> | null = null;
  /** Vidéo chargée dans le lecteur YouTube. */
  private loadedVideo: string | null = null;
  /** L'utilisateur veut que ça joue (sert à ignorer un démarrage arrivé après une pause). */
  private wantPlay = false;
  /** Vidéos illisibles pendant cette session : sautées automatiquement. */
  private failed = new Set<number>();
  private started = false;

  /** Cadre (invisible) où le lecteur YouTube sera créé. */
  attach(host: HTMLElement) {
    this.host = host;
  }

  async init() {
    if (this.started) return;
    this.started = true;
    try {
      this.tracks = await api.getPlaylist();
    } catch (error) {
      this.addError = message(error);
    }
    if (this.currentId !== null && !this.current) this.setCurrent(null);
    this.durationMs = this.current?.durationMs ?? 0;
    setInterval(() => {
      if (this.status === 'playing') this.readTime();
    }, POLL_MS);
  }

  // ---------- Playlist ----------

  /** Ajoute une vidéo à partir d'un lien. Renvoie vrai si elle a été ajoutée. */
  add = async (link: string): Promise<boolean> => {
    this.addError = null;
    const videoId = parseVideoId(link);
    if (!videoId) {
      this.addError = "Ce n'est pas un lien de vidéo YouTube.";
      return false;
    }
    if (this.tracks.some((track) => track.videoId === videoId)) {
      this.addError = 'Cette vidéo est déjà dans la playlist.';
      return false;
    }
    this.adding = true;
    try {
      const info = await fetchVideoInfo(videoId);
      this.tracks = await api.addTrack(videoId, info.title, info.author);
      return true;
    } catch (error) {
      this.addError = message(error);
      return false;
    } finally {
      this.adding = false;
    }
  };

  remove = async (id: number) => {
    const wasCurrent = id === this.currentId;
    const wasPlaying = wasCurrent && this.playing;
    const next = wasCurrent ? this.neighbour(1) : null;
    try {
      this.tracks = await api.deleteTrack(id);
    } catch (error) {
      this.addError = message(error);
      return;
    }
    this.failed.delete(id);
    if (!wasCurrent) return;
    if (wasPlaying && next !== null && next !== id) {
      this.playTrack(next);
    } else {
      this.stop();
      this.setCurrent(null);
    }
  };

  // ---------- Lecture ----------

  playTrack = async (id: number) => {
    const track = this.tracks.find((t) => t.id === id);
    if (!track) return;
    this.setCurrent(id);
    this.error = null;
    this.timeMs = 0;
    this.durationMs = track.durationMs ?? 0;
    this.live = false;
    this.status = 'loading';
    this.wantPlay = true;
    try {
      await this.load(track.videoId);
    } catch (error) {
      this.status = 'idle';
      this.error = message(error);
    }
  };

  /** Lecture / pause. Sans vidéo en cours, lance la première de la playlist. */
  toggle = () => {
    if (this.playing) {
      this.wantPlay = false;
      this.yt?.pauseVideo();
      this.status = 'paused';
      return;
    }
    const track = this.current ?? this.tracks[0];
    if (!track) return;
    if (this.yt && this.loadedVideo === track.videoId && !this.error) {
      this.wantPlay = true;
      this.yt.playVideo();
      this.status = 'loading';
    } else {
      this.playTrack(track.id);
    }
  };

  next = () => {
    const id = this.neighbour(1);
    if (id !== null) this.playTrack(id);
  };

  /** Après 3 s de lecture : revient au début. Sinon : vidéo précédente. */
  previous = () => {
    if (this.timeMs > RESTART_THRESHOLD_MS && this.isLoaded()) {
      this.seekTo(0);
      return;
    }
    const id = this.neighbour(-1);
    if (id !== null) this.playTrack(id);
  };

  /** Va à une position de la vidéo (0 = début, 1 = fin). */
  seek = (fraction: number) => {
    if (!this.isLoaded() || this.durationMs <= 0) return;
    this.seekTo(Math.max(0, Math.min(1, fraction)) * this.durationMs);
  };

  /** Curseur de volume, de 0 (coupé) à 100. Retenu pour les prochaines lectures. */
  setVolume = (value: number) => {
    const volume = clampPercent(value);
    this.volume = volume;
    if (volume > 0) this.volumeBeforeMute = volume;
    this.applyVolume();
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
    if (event.deltaY === 0) return;
    this.setVolume(this.volume + (event.deltaY < 0 ? WHEEL_STEP : -WHEEL_STEP));
  };

  /** Avance ou recule de quelques secondes (flèches du clavier sur la barre). */
  skipBy = (deltaMs: number) => {
    if (!this.isLoaded() || this.durationMs <= 0) return;
    this.seekTo(Math.max(0, Math.min(this.durationMs, this.timeMs + deltaMs)));
  };

  // ---------- Interne ----------

  private setCurrent(id: number | null) {
    this.currentId = id;
    try {
      if (id === null) localStorage.removeItem(STORAGE_KEY);
      else localStorage.setItem(STORAGE_KEY, String(id));
    } catch {
      // stockage indisponible : la dernière vidéo sera oubliée au prochain lancement
    }
  }

  private applyVolume() {
    if (!this.yt) return;
    this.yt.setVolume(outputVolume(this.volume));
    if (this.volume > 0) this.yt.unMute();
  }

  private isLoaded() {
    return this.yt !== null && this.current !== null && this.loadedVideo === this.current.videoId;
  }

  private seekTo(ms: number) {
    this.yt?.seekTo(ms / 1000, true);
    this.timeMs = ms;
  }

  private stop() {
    this.wantPlay = false;
    this.yt?.stopVideo();
    this.loadedVideo = null;
    this.status = 'idle';
    this.timeMs = 0;
    this.durationMs = 0;
    this.live = false;
    this.error = null;
  }

  /** Vidéo voisine dans la playlist (en boucle), en sautant les vidéos illisibles si demandé. */
  private neighbour(direction: 1 | -1, skipFailed = false): number | null {
    const list = this.tracks;
    const index = list.findIndex((track) => track.id === this.currentId);
    for (let step = 1; step <= list.length; step++) {
      const candidate = list[(((index + direction * step) % list.length) + list.length) % list.length];
      if (!skipFailed || !this.failed.has(candidate.id)) return candidate.id;
    }
    return null;
  }

  /** Charge une vidéo (elle démarre seule). Crée le lecteur YouTube au premier appel. */
  private async load(videoId: string) {
    if (!this.yt) {
      this.creating ??= this.create(videoId).catch((error) => {
        this.creating = null; // on pourra réessayer
        throw error;
      });
      await this.creating;
      if (this.loadedVideo === videoId) return; // créé avec cette vidéo
    }
    this.yt!.loadVideoById(videoId);
    this.loadedVideo = videoId;
  }

  private async create(videoId: string) {
    if (!this.host) throw new Error('Lecteur indisponible.');
    const YT = await loadYouTubeApi();
    await new Promise<void>((resolve) => {
      // Le lecteur remplace l'élément donné : on lui en donne un à lui.
      const target = document.createElement('div');
      this.host!.replaceChildren(target);
      new YT.Player(target, {
        width: 200,
        height: 200,
        videoId,
        playerVars: {
          autoplay: 1,
          controls: 0,
          disablekb: 1,
          fs: 0,
          iv_load_policy: 3,
          playsinline: 1,
          rel: 0,
          origin: window.location.origin,
        },
        events: {
          onReady: (event) => {
            this.yt = event.target;
            this.loadedVideo = videoId;
            this.applyVolume();
            resolve();
          },
          onStateChange: (event) => this.onState(event.data),
          onError: (event) => this.onError(event.data),
        },
      });
    });
  }

  private onState(state: number) {
    switch (state) {
      case YT_STATE.PLAYING:
        if (!this.wantPlay) {
          this.yt?.pauseVideo(); // démarrage arrivé après une pause demandée
          return;
        }
        this.status = 'playing';
        this.error = null;
        this.readTime();
        this.learnDuration();
        break;
      case YT_STATE.PAUSED:
        this.status = 'paused';
        this.readTime();
        break;
      case YT_STATE.BUFFERING:
        if (this.status !== 'playing') this.status = 'loading';
        break;
      case YT_STATE.ENDED:
        this.timeMs = this.durationMs;
        this.next(); // la playlist tourne en boucle
        break;
    }
  }

  private onError(code: number) {
    const track = this.current;
    this.error = playerErrorText(code);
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

  private readTime() {
    if (!this.yt) return;
    this.timeMs = this.yt.getCurrentTime() * 1000;
    const duration = this.yt.getDuration() * 1000;
    if (duration > 0) this.durationMs = duration;
    this.live = this.yt.getVideoData?.()?.isLive ?? false;
  }

  /** Enregistre la durée de la vidéo la première fois qu'elle est connue. */
  private async learnDuration() {
    const track = this.current;
    if (!track || this.live || track.durationMs !== null || this.durationMs <= 0) return;
    try {
      this.tracks = await api.setTrackDuration(track.id, Math.round(this.durationMs));
    } catch {
      // pas grave : la durée sera notée à la prochaine lecture
    }
  }
}

export const player = new Player();
