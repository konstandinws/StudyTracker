// Mises à jour : lit latest.json sur le repo public des releases (voir docs/RELEASES.md).
// Au démarrage puis toutes les 6 h ; rien n'est installé sans un clic.
import { check, type Update } from '@tauri-apps/plugin-updater';
import { api } from './api';

const CHECK_EVERY_MS = 6 * 60 * 60 * 1000;

type Phase = 'idle' | 'available' | 'downloading' | 'installing' | 'error';

class Updater {
  phase = $state<Phase>('idle');
  /** Version proposée ("0.2.0"). */
  version = $state('');
  /** Téléchargement : 0 à 1, ou null si la taille est inconnue. */
  progress = $state<number | null>(null);
  error = $state<string | null>(null);
  /** Bandeau fermé pour cette version (il revient au prochain démarrage). */
  dismissed = $state(false);

  private update: Update | null = null;
  private started = false;

  init() {
    // En dev, l'app n'est pas signée et la version ne bouge pas : pas de vérification.
    if (this.started || import.meta.env.DEV) return;
    this.started = true;
    void this.check();
    setInterval(() => void this.check(), CHECK_EVERY_MS);
  }

  async check() {
    if (this.phase !== 'idle' && this.phase !== 'available') return;
    try {
      const update = await check();
      if (!update || update.version === this.update?.version) return;
      await this.update?.close();
      this.update = update;
      this.version = update.version;
      this.dismissed = false;
      this.phase = 'available';
    } catch {
      // Hors ligne ou release pas encore publiée : on réessaiera plus tard, sans rien afficher.
    }
  }

  /** Télécharge, met le chrono en pause, puis installe : l'app se ferme et se relance. */
  async install() {
    const update = this.update;
    if (!update || (this.phase !== 'available' && this.phase !== 'error')) return;
    this.phase = 'downloading';
    this.progress = 0;
    this.error = null;
    let total: number | null = null;
    let received = 0;
    try {
      await update.download((event) => {
        if (event.event === 'Started') {
          total = event.data.contentLength ?? null;
          this.progress = total ? 0 : null;
        } else if (event.event === 'Progress') {
          received += event.data.chunkLength;
          if (total) this.progress = Math.min(1, received / total);
        }
      });
      this.phase = 'installing';
      // L'installeur ferme l'app sans passer par sa fermeture normale.
      await api.pauseMain().catch(() => {});
      await update.install();
    } catch (error) {
      this.phase = 'error';
      this.error = typeof error === 'string' ? error : String(error);
    }
  }
}

export const updater = new Updater();
