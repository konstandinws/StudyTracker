// Ce qui est commun aux sources de musique (YouTube, Spotify) : reconnaître un lien,
// lire son titre et son image, et ce qu'un lecteur de source doit savoir faire.
// Ajouter une source = un nouveau fichier qui fournit ces fonctions et un `Engine`.
import { fetchSpotifyInfo, parseSpotifyUri, spotifyKindLabel } from './spotify';
import type { TrackView } from './types';
import { fetchVideoInfo, parseVideoId, thumbnailUrl } from './youtube';

export type Source = 'youtube' | 'spotify';

/** Source d'un son, d'après son URI ("youtube:…", "spotify:…"). */
export function sourceOf(uri: string): Source {
  return uri.startsWith('spotify:') ? 'spotify' : 'youtube';
}

/** Ce que le lecteur de la source attend : l'identifiant YouTube, ou l'URI Spotify entière. */
export function refOf(uri: string): string {
  return sourceOf(uri) === 'youtube' ? uri.slice('youtube:'.length) : uri;
}

/** URI d'un lien YouTube ou Spotify collé, ou null. */
export function parseLink(link: string): string | null {
  const spotify = parseSpotifyUri(link);
  if (spotify) return spotify;
  const videoId = parseVideoId(link);
  return videoId ? `youtube:${videoId}` : null;
}

/**
 * Le texte tapé ressemble-t-il à un lien (même mal copié) ? Sinon, c'est un titre à
 * chercher sur YouTube. Un identifiant de vidéo seul compte comme un titre : « Unstoppable »
 * a aussi 11 lettres.
 */
export function looksLikeLink(text: string): boolean {
  const word = text.trim();
  return (
    !/\s/.test(word) &&
    /:\/\/|^spotify:|youtube\.com|youtu\.be|spotify\.com|spotify\.link|spoti\.fi/i.test(word)
  );
}

/** Pourquoi un lien n'a pas été reconnu. */
export function linkError(link: string): string {
  if (/spotify\.link|spoti\.fi/i.test(link)) {
    return 'Lien Spotify raccourci : ouvre-le, puis copie le lien complet (open.spotify.com/…).';
  }
  if (/spotify\.com/i.test(link)) {
    return 'Ce lien Spotify ne mène pas à un titre, un album, une playlist ou un podcast.';
  }
  return "Ce n'est pas un lien YouTube ou Spotify.";
}

export interface LinkInfo {
  title: string;
  author: string;
  thumbnailUrl: string | null;
}

/** Titre (et chaîne, image) d'un son, demandés à sa source. */
export async function fetchLinkInfo(uri: string): Promise<LinkInfo> {
  if (sourceOf(uri) === 'spotify') {
    const info = await fetchSpotifyInfo(uri);
    return { title: info.title, author: '', thumbnailUrl: info.thumbnailUrl };
  }
  const info = await fetchVideoInfo(refOf(uri));
  return { title: info.title, author: info.author, thumbnailUrl: null };
}

/** Image d'un son (miniature YouTube, ou pochette Spotify). */
export function thumbnailOf(track: TrackView): string | null {
  if (track.thumbnailUrl) return track.thumbnailUrl;
  return sourceOf(track.uri) === 'youtube' ? thumbnailUrl(refOf(track.uri)) : null;
}

/** Sous-titre d'un son : la chaîne YouTube, ou « Spotify · Album ». */
export function subtitleOf(track: TrackView): string {
  return sourceOf(track.uri) === 'spotify' ? `Spotify · ${spotifyKindLabel(track.uri)}` : track.author;
}

// ---------- Lecteurs ----------

/** Ce que le lecteur de l'app attend du lecteur d'une source. */
export interface Engine {
  /** Le volume se règle-t-il depuis l'app ? (Spotify : non.) */
  readonly canSetVolume: boolean;
  /** Charge un son (`refOf(uri)`) et le lance. Crée le lecteur de la source au premier appel. */
  load(ref: string): Promise<void>;
  play(): void;
  pause(): void;
  /** Arrête et oublie le son chargé. */
  stop(): void;
  seekTo(ms: number): void;
  /** 0 à 100, tel qu'envoyé à la source. */
  setVolume(volume: number): void;
  /** Recrée le lecteur au prochain son (après une connexion à Spotify, par exemple). */
  reset(): void;
}

/** Ce que le lecteur d'une source signale. Chaque appel dit de quel lecteur il vient. */
export interface EngineListener {
  onPlaying(engine: Engine): void;
  onPaused(engine: Engine): void;
  onBuffering(engine: Engine): void;
  onEnded(engine: Engine): void;
  /** Position et durée (0 si inconnue), en ms ; `live` : direct, sans durée. */
  onTime(engine: Engine, timeMs: number, durationMs: number, live: boolean): void;
  onError(engine: Engine, message: string): void;
}
