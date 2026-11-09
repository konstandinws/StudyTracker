// YouTube : lire un lien, récupérer le titre (oEmbed), charger le lecteur officiel
// (IFrame Player API). Aucune clé d'API nécessaire.
import type { Engine, EngineListener } from './music';

const VIDEO_ID = /^[A-Za-z0-9_-]{11}$/;

/** Le propriétaire de la vidéo interdit sa lecture hors de YouTube. */
export const NOT_EMBEDDABLE =
  "Le propriétaire de cette vidéo n'autorise pas sa lecture en dehors de YouTube.";

/**
 * Identifiant de la vidéo d'un lien YouTube, ou null.
 * Accepte youtube.com/watch?v=…, youtu.be/…, /shorts/…, /live/…, /embed/…,
 * music.youtube.com, et l'identifiant seul.
 */
export function parseVideoId(input: string): string | null {
  const text = input.trim();
  if (VIDEO_ID.test(text)) return text;
  let url: URL;
  try {
    url = new URL(text.includes('://') ? text : `https://${text}`);
  } catch {
    return null;
  }
  const host = url.hostname.replace(/^(www|m|music)\./, '');
  let id: string | null = null;
  if (host === 'youtu.be') {
    id = url.pathname.split('/')[1] ?? null;
  } else if (host === 'youtube.com' || host === 'youtube-nocookie.com') {
    id =
      url.pathname === '/watch'
        ? url.searchParams.get('v')
        : (url.pathname.match(/^\/(?:embed|shorts|live|v)\/([^/]+)/)?.[1] ?? null);
  }
  return id && VIDEO_ID.test(id) ? id : null;
}

/** Miniature 16:9 (320 × 180). */
export function thumbnailUrl(videoId: string): string {
  return `https://i.ytimg.com/vi/${videoId}/mqdefault.jpg`;
}

export interface VideoInfo {
  title: string;
  /** Nom de la chaîne. */
  author: string;
}

/** Titre et chaîne d'une vidéo, via oEmbed (YouTube autorise l'appel depuis l'app). */
export async function fetchVideoInfo(videoId: string): Promise<VideoInfo> {
  const watch = `https://www.youtube.com/watch?v=${videoId}`;
  let response: Response;
  try {
    response = await fetch(`https://www.youtube.com/oembed?format=json&url=${encodeURIComponent(watch)}`);
  } catch {
    throw new Error('Impossible de joindre YouTube : vérifie ta connexion internet.');
  }
  if (response.status === 401 || response.status === 403) throw new Error(NOT_EMBEDDABLE);
  const data = response.ok ? await response.json().catch(() => null) : null;
  if (typeof data?.title !== 'string') throw new Error('Vidéo introuvable, privée ou supprimée.');
  return { title: data.title, author: typeof data.author_name === 'string' ? data.author_name : '' };
}

// ---------- Lecteur officiel (IFrame Player API) ----------

/** États du lecteur YouTube. */
export const YT_STATE = { UNSTARTED: -1, ENDED: 0, PLAYING: 1, PAUSED: 2, BUFFERING: 3, CUED: 5 } as const;

/** La partie du lecteur YouTube dont l'app se sert. */
export interface YTPlayer {
  loadVideoById(videoId: string): void;
  playVideo(): void;
  pauseVideo(): void;
  stopVideo(): void;
  seekTo(seconds: number, allowSeekAhead: boolean): void;
  getCurrentTime(): number;
  getDuration(): number;
  /** 0 à 100. */
  setVolume(volume: number): void;
  unMute(): void;
  /** Non documenté, mais stable : sert à savoir si c'est un direct. */
  getVideoData?(): { isLive?: boolean };
}

interface YTEvent<T = unknown> {
  target: YTPlayer;
  data: T;
}

interface YTNamespace {
  Player: new (
    element: HTMLElement,
    options: {
      width: number;
      height: number;
      videoId: string;
      playerVars: Record<string, string | number>;
      events: {
        onReady: (event: YTEvent) => void;
        onStateChange: (event: YTEvent<number>) => void;
        onError: (event: YTEvent<number>) => void;
      };
    },
  ) => unknown;
}

let apiLoading: Promise<YTNamespace> | null = null;

/** Charge le script du lecteur YouTube, une seule fois. */
export function loadYouTubeApi(): Promise<YTNamespace> {
  apiLoading ??= new Promise<YTNamespace>((resolve, reject) => {
    const w = window as unknown as {
      YT?: YTNamespace & { loaded?: number };
      onYouTubeIframeAPIReady?: () => void;
    };
    if (w.YT?.Player) {
      resolve(w.YT);
      return;
    }
    w.onYouTubeIframeAPIReady = () => resolve(w.YT!);
    const script = document.createElement('script');
    script.src = 'https://www.youtube.com/iframe_api';
    script.onerror = () => {
      apiLoading = null; // on pourra réessayer
      reject(new Error('Impossible de charger le lecteur YouTube : vérifie ta connexion internet.'));
    };
    document.head.append(script);
  });
  return apiLoading;
}

/** Message lisible pour un code d'erreur du lecteur YouTube. */
export function playerErrorText(code: number): string {
  switch (code) {
    case 2:
      return 'Lien de vidéo invalide.';
    case 5:
      return 'Le lecteur YouTube ne peut pas lire cette vidéo ici.';
    case 100:
      return 'Vidéo introuvable, privée ou supprimée.';
    case 101:
    case 150:
      return NOT_EMBEDDABLE;
    case 153:
      return 'YouTube refuse la lecture dans cette fenêtre (configuration du lecteur).';
    default:
      return `Lecture impossible (erreur YouTube ${code}).`;
  }
}

// ---------- Lecteur YouTube pour l'app ----------

const POLL_MS = 250; // fréquence à laquelle on relit la position

/** Le lecteur officiel YouTube, piloté par l'app (voir `Engine` dans music.ts). */
export class YouTubeEngine implements Engine {
  readonly canSetVolume = true;
  private yt: YTPlayer | null = null;
  private creating: Promise<void> | null = null;
  /** Vidéo chargée (null après stop). */
  private loaded: string | null = null;
  private volume = 100;

  constructor(
    private container: HTMLElement,
    private listener: EngineListener,
  ) {}

  async load(videoId: string) {
    if (!this.yt) {
      this.creating ??= this.create(videoId).catch((error) => {
        this.creating = null; // on pourra réessayer
        throw error;
      });
      await this.creating;
      if (this.loaded === videoId) return; // créé avec cette vidéo : elle démarre seule
    }
    this.yt!.loadVideoById(videoId);
    this.loaded = videoId;
  }

  play() {
    this.yt?.playVideo();
  }

  pause() {
    this.yt?.pauseVideo();
  }

  stop() {
    this.yt?.stopVideo();
    this.loaded = null;
  }

  seekTo(ms: number) {
    this.yt?.seekTo(ms / 1000, true);
  }

  setVolume(volume: number) {
    this.volume = volume;
    if (!this.yt) return;
    this.yt.setVolume(volume);
    if (volume > 0) this.yt.unMute();
  }

  reset() {
    // rien à faire : le lecteur YouTube n'a pas de session à recharger
  }

  private async create(videoId: string) {
    const YT = await loadYouTubeApi();
    await new Promise<void>((resolve) => {
      // Le lecteur remplace l'élément donné : on lui en donne un à lui.
      const target = document.createElement('div');
      this.container.replaceChildren(target);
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
            this.loaded = videoId;
            this.setVolume(this.volume);
            setInterval(() => this.report(), POLL_MS);
            resolve();
          },
          onStateChange: (event) => this.onState(event.data),
          onError: (event) => this.listener.onError(this, playerErrorText(event.data)),
        },
      });
    });
  }

  /** Position, durée, direct ou pas. */
  private report() {
    if (!this.yt || !this.loaded) return;
    this.listener.onTime(
      this,
      this.yt.getCurrentTime() * 1000,
      this.yt.getDuration() * 1000,
      this.yt.getVideoData?.()?.isLive ?? false,
    );
  }

  private onState(state: number) {
    if (!this.loaded) return; // arrêté
    switch (state) {
      case YT_STATE.PLAYING:
        this.report();
        this.listener.onPlaying(this);
        break;
      case YT_STATE.PAUSED:
        this.report();
        this.listener.onPaused(this);
        break;
      case YT_STATE.BUFFERING:
        this.listener.onBuffering(this);
        break;
      case YT_STATE.ENDED:
        this.listener.onEnded(this);
        break;
    }
  }
}
