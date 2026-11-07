// Spotify : lire un lien, récupérer le titre et la pochette (oEmbed), et piloter le
// lecteur Spotify intégré (Embed iFrame API). Aucune clé d'API nécessaire.
//
// Limites de Spotify (pas de l'app) :
// - sans compte connecté dans l'app, le lecteur ne joue que des extraits de 30 s ;
// - le volume ne se règle pas depuis l'app (l'API n'en donne pas le moyen) ;
// - la fin d'un titre n'est pas signalée : on la déduit de la position.
import type { Engine, EngineListener } from './music';

const SPOTIFY_ID = /^[A-Za-z0-9]{22}$/;
const KINDS = ['track', 'album', 'playlist', 'episode', 'show', 'artist'] as const;
type Kind = (typeof KINDS)[number];

const KIND_LABELS: Record<Kind, string> = {
  track: 'Titre',
  album: 'Album',
  playlist: 'Playlist',
  episode: 'Épisode',
  show: 'Podcast',
  artist: 'Artiste',
};

const isKind = (value: string): value is Kind => (KINDS as readonly string[]).includes(value);

/** Sans compte connecté, Spotify ne joue que des extraits de 30 s. */
export const PREVIEW_MAX_MS = 30_500;

/**
 * URI Spotify ("spotify:album:…") d'un lien open.spotify.com ou d'une URI collée, ou null.
 * Accepte /intl-fr/…, /embed/… et les paramètres (?si=…).
 */
export function parseSpotifyUri(input: string): string | null {
  const text = input.trim();
  const uri = text.match(/^spotify:([a-z]+):([A-Za-z0-9]{22})$/);
  if (uri) return isKind(uri[1]) ? text : null;
  let url: URL;
  try {
    url = new URL(text.includes('://') ? text : `https://${text}`);
  } catch {
    return null;
  }
  if (url.hostname !== 'open.spotify.com' && url.hostname !== 'play.spotify.com') return null;
  const parts = url.pathname
    .split('/')
    .filter((part) => part && part !== 'embed' && !part.startsWith('intl-'));
  const [kind, id] = parts;
  return kind && id && isKind(kind) && SPOTIFY_ID.test(id) ? `spotify:${kind}:${id}` : null;
}

/** "Titre", "Album", "Playlist"… */
export function spotifyKindLabel(uri: string): string {
  const kind = uri.split(':')[1] ?? '';
  return isKind(kind) ? KIND_LABELS[kind] : 'Spotify';
}

/** Un seul morceau (titre, épisode) plutôt qu'une collection (album, playlist…). */
export function isSingle(uri: string): boolean {
  const kind = uri.split(':')[1];
  return kind === 'track' || kind === 'episode';
}

/** Titre et pochette, via oEmbed (Spotify autorise l'appel depuis l'app). */
export async function fetchSpotifyInfo(uri: string): Promise<{ title: string; thumbnailUrl: string | null }> {
  const [, kind, id] = uri.split(':');
  const link = `https://open.spotify.com/${kind}/${id}`;
  let response: Response;
  try {
    response = await fetch(`https://open.spotify.com/oembed?url=${encodeURIComponent(link)}`);
  } catch {
    throw new Error('Impossible de joindre Spotify : vérifie ta connexion internet.');
  }
  const data = response.ok ? await response.json().catch(() => null) : null;
  if (typeof data?.title !== 'string') throw new Error('Contenu Spotify introuvable ou privé.');
  return {
    title: data.title,
    thumbnailUrl: typeof data.thumbnail_url === 'string' ? data.thumbnail_url : null,
  };
}

// ---------- Lecteur Spotify (Embed iFrame API) ----------

interface PlaybackUpdate {
  isPaused: boolean;
  isBuffering: boolean;
  /** ms */
  duration: number;
  /** ms */
  position: number;
}

interface SpotifyController {
  loadUri(uri: string): void;
  play(): void;
  pause(): void;
  /** Reprend, ou démarre si rien n'a encore été joué. */
  resume(): void;
  /** En secondes. */
  seek(seconds: number): void;
  destroy(): void;
  addListener(event: string, callback: (event: { data: unknown }) => void): void;
}

interface SpotifyIFrameApi {
  createController(
    element: HTMLElement,
    options: { uri: string; width: number; height: number },
    callback: (controller: SpotifyController) => void,
  ): void;
}

let apiLoading: Promise<SpotifyIFrameApi> | null = null;

/** Charge le script du lecteur Spotify, une seule fois. */
function loadSpotifyApi(): Promise<SpotifyIFrameApi> {
  apiLoading ??= new Promise<SpotifyIFrameApi>((resolve, reject) => {
    const w = window as unknown as { onSpotifyIframeApiReady?: (api: SpotifyIFrameApi) => void };
    w.onSpotifyIframeApiReady = (api) => resolve(api);
    const script = document.createElement('script');
    script.src = 'https://open.spotify.com/embed/iframe-api/v1';
    script.onerror = () => {
      apiLoading = null; // on pourra réessayer
      reject(new Error('Impossible de charger le lecteur Spotify : vérifie ta connexion internet.'));
    };
    document.head.append(script);
  });
  return apiLoading;
}

const END_MARGIN_MS = 400; // position à moins de 0,4 s de la fin : le titre est fini…
const END_WAIT_MS = 3000; // …sauf si le titre suivant d'un album ou d'une playlist démarre

/** Le lecteur Spotify intégré, piloté par l'app (voir `Engine` dans music.ts). */
export class SpotifyEngine implements Engine {
  readonly canSetVolume = false;
  private controller: SpotifyController | null = null;
  private creating: Promise<void> | null = null;
  /** URI chargée (null après stop). */
  private loaded: string | null = null;
  private endTimer = 0;

  constructor(
    private container: HTMLElement,
    private listener: EngineListener,
  ) {}

  async load(uri: string) {
    this.clearEnd();
    if (!this.controller) {
      this.creating ??= this.create(uri).catch((error) => {
        this.creating = null;
        throw error;
      });
      await this.creating;
    }
    if (this.loaded !== uri) this.controller!.loadUri(uri);
    this.loaded = uri;
    this.controller!.play();
  }

  play() {
    this.controller?.resume();
  }

  pause() {
    this.controller?.pause();
  }

  stop() {
    this.clearEnd();
    this.controller?.pause();
    this.loaded = null;
  }

  seekTo(ms: number) {
    this.controller?.seek(Math.round(ms / 1000));
  }

  setVolume() {
    // impossible : l'API du lecteur Spotify ne règle pas le volume
  }

  /** Recrée le lecteur au prochain son : utile après une connexion à Spotify. */
  reset() {
    this.clearEnd();
    this.controller?.destroy();
    this.controller = null;
    this.creating = null;
    this.loaded = null;
  }

  private async create(uri: string) {
    const api = await loadSpotifyApi();
    await new Promise<void>((resolve) => {
      const target = document.createElement('div');
      this.container.replaceChildren(target);
      api.createController(target, { uri, width: 300, height: 152 }, (controller) => {
        this.controller = controller;
        this.loaded = uri;
        let ready = false;
        controller.addListener('ready', () => {
          if (ready) return;
          ready = true;
          resolve();
        });
        controller.addListener('playback_update', (event) =>
          this.onUpdate(event.data as PlaybackUpdate),
        );
        // Titre suivant d'un album ou d'une playlist : ce n'était pas la fin.
        controller.addListener('playback_started', () => this.clearEnd());
      });
    });
  }

  private onUpdate({ isPaused, isBuffering, duration, position }: PlaybackUpdate) {
    if (!this.loaded) return; // arrêté
    this.listener.onTime(this, position, duration, false);
    if (isBuffering) this.listener.onBuffering(this);
    else if (isPaused) this.listener.onPaused(this);
    else this.listener.onPlaying(this);

    // Spotify ne signale pas la fin : la position atteint la durée et n'avance plus.
    if (duration > 0 && position >= duration - END_MARGIN_MS) {
      this.endTimer ||= window.setTimeout(() => {
        this.endTimer = 0;
        if (this.loaded) this.listener.onEnded(this);
      }, END_WAIT_MS);
    } else {
      this.clearEnd();
    }
  }

  private clearEnd() {
    clearTimeout(this.endTimer);
    this.endTimer = 0;
  }
}
