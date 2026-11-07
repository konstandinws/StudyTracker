// YouTube : lire un lien, récupérer le titre (oEmbed), charger le lecteur officiel
// (IFrame Player API). Aucune clé d'API nécessaire.

const VIDEO_ID = /^[A-Za-z0-9_-]{11}$/;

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
  if (response.status === 401 || response.status === 403) {
    throw new Error("Le propriétaire de cette vidéo n'autorise pas sa lecture en dehors de YouTube.");
  }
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
      return "Le propriétaire de cette vidéo n'autorise pas sa lecture en dehors de YouTube.";
    case 153:
      return 'YouTube refuse la lecture dans cette fenêtre (configuration du lecteur).';
    default:
      return `Lecture impossible (erreur YouTube ${code}).`;
  }
}
