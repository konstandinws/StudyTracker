// Glisser-déposer dans une liste verticale (tâches, sons).
// L'élément saisi par sa poignée suit le pointeur ; le panneau décide de sa place provisoire
// (les voisins glissent grâce à `animate:move`) et enregistre l'ordre au lâcher.
// Près du haut ou du bas de la liste, elle défile toute seule.
//
// Côté panneau :
// - la liste : `bind:this={drag.list}`, en `position: relative`, qui défile (overflow-y) ;
// - chaque élément déplaçable : `data-key={key}`, même dans une sous-liste ;
// - l'élément glissé (`drag.key === key`) : `style:transform="translateY({drag.offset}px)"` ;
// - la poignée : `onpointerdown={(event) => drag.grab(key, event)}` ;
// - `onDestroy(drag.cancel)`.
import { tick } from 'svelte';

const EDGE_PX = 32; // près du haut ou du bas de la liste : défilement automatique
const SCROLL_PX_PER_MS = 0.5; // vitesse maximale du défilement automatique (500 px/s)
const MAX_FRAME_MS = 50; // une image en retard ne fait pas bondir la liste

export interface DragHandlers<K> {
  /** Un glisser commence, avant que `drag.key` ne soit posé : retenir l'ordre de départ. */
  start?: (key: K) => void;
  /** Le pointeur a bougé. `middle` : hauteur du milieu de l'élément glissé dans le contenu
   *  de la liste. Range l'élément à sa place provisoire ; renvoie vrai si elle a changé. */
  move: (key: K, middle: number) => boolean;
  /** L'élément est lâché (`drag.key` est déjà remis à null) : enregistrer le nouvel ordre. */
  drop: (key: K) => void;
}

export class ListDrag<K extends string | number> {
  /** La liste qui contient les éléments. */
  list = $state<HTMLElement>();
  /** Élément glissé, ou null. */
  key = $state<K | null>(null);
  /** Décalage vertical de l'élément glissé. */
  offset = $state(0);

  private handlers: DragHandlers<K>;
  private grabDelta = 0; // où l'élément a été saisi, depuis son bord haut
  private pointer: PointerEvent | null = null; // dernière position du pointeur
  private frame = 0;
  private lastFrame = 0;
  private scrollCarry = 0; // fraction de pixel pas encore défilée

  constructor(handlers: DragHandlers<K>) {
    this.handlers = handlers;
  }

  el(key: K): HTMLElement | null {
    return this.list?.querySelector<HTMLElement>(`[data-key="${key}"]`) ?? null;
  }

  /** Haut d'un élément dans le contenu de la liste, même dans une sous-liste.
   *  offsetTop ignore les animations en cours, ce qui évite les sauts. */
  topOf(el: HTMLElement): number {
    let top = 0;
    for (let node: HTMLElement | null = el; node && node !== this.list; ) {
      top += node.offsetTop;
      node = node.offsetParent as HTMLElement | null;
    }
    return top;
  }

  middleOf(el: HTMLElement): number {
    return this.topOf(el) + el.offsetHeight / 2;
  }

  /** Place de l'élément glissé parmi `others` : le nombre de ceux dont le milieu est au-dessus du sien. */
  indexAt(others: K[], middle: number): number {
    return others.filter((key) => {
      const other = this.el(key);
      return other !== null && this.middleOf(other) < middle;
    }).length;
  }

  grab = (key: K, event: PointerEvent) => {
    if (event.button !== 0 || !this.list) return;
    const el = this.el(key);
    if (!el) return;
    event.preventDefault();
    this.handlers.start?.(key);
    this.key = key;
    this.offset = 0;
    this.grabDelta = this.pointerY(event) - this.topOf(el);
    this.pointer = null;
    this.lastFrame = 0;
    this.scrollCarry = 0;
    this.frame = requestAnimationFrame(this.scrollLoop);
    document.body.classList.add('dragging');
    window.addEventListener('pointermove', this.onMove);
    window.addEventListener('pointerup', this.onEnd);
    window.addEventListener('pointercancel', this.onEnd);
  };

  /** Abandonne le glisser en cours sans rien enregistrer (le panneau disparaît). */
  cancel = () => {
    if (this.key === null) return;
    this.stop();
    this.key = null;
    this.offset = 0;
  };

  /** Position du pointeur dans le contenu de la liste (défilement compris). */
  private pointerY(event: PointerEvent): number {
    if (!this.list) return 0;
    return event.clientY - this.list.getBoundingClientRect().top + this.list.scrollTop;
  }

  /** Décalage qui garde l'élément sous le pointeur, sans sortir du contenu de la liste :
   *  sinon l'élément agrandit la zone à faire défiler et la liste défile sans fin. */
  private offsetFor(el: HTMLElement, top: number): number {
    const last = this.list?.lastElementChild as HTMLElement | null;
    const bottom = last ? this.topOf(last) + last.offsetHeight : 0;
    return Math.max(0, Math.min(top, bottom - el.offsetHeight)) - this.topOf(el);
  }

  private onMove = async (event: PointerEvent) => {
    const key = this.key;
    const el = key === null ? null : this.el(key);
    if (key === null || !el) return;
    this.pointer = event;

    const top = this.pointerY(event) - this.grabDelta;
    if (this.handlers.move(key, top + el.offsetHeight / 2)) await tick();

    if (this.key !== key) return; // lâché pendant l'attente
    const current = this.el(key); // nouvel élément s'il a changé de sous-liste
    if (current) this.offset = this.offsetFor(current, top);
  };

  private onEnd = () => {
    this.stop();
    const key = this.key;
    this.key = null;
    this.offset = 0;
    if (key !== null) this.handlers.drop(key);
  };

  private stop() {
    window.removeEventListener('pointermove', this.onMove);
    window.removeEventListener('pointerup', this.onEnd);
    window.removeEventListener('pointercancel', this.onEnd);
    cancelAnimationFrame(this.frame);
    this.pointer = null;
    document.body.classList.remove('dragging');
  }

  /** À chaque image pendant un glisser : fait défiler la liste si le pointeur approche de son
   *  haut ou de son bas. La vitesse dépend du temps (pas du nombre de mouvements de souris)
   *  et augmente à l'approche du bord. */
  private scrollLoop = (time: number) => {
    this.frame = requestAnimationFrame(this.scrollLoop);
    const elapsed = this.lastFrame ? Math.min(time - this.lastFrame, MAX_FRAME_MS) : 0;
    this.lastFrame = time;
    const list = this.list;
    if (!list || !this.pointer) return;

    const box = list.getBoundingClientRect();
    const y = this.pointer.clientY;
    const depth =
      y < box.top + EDGE_PX
        ? y - (box.top + EDGE_PX)
        : y > box.bottom - EDGE_PX
          ? y - (box.bottom - EDGE_PX)
          : 0;
    if (depth === 0) {
      this.scrollCarry = 0;
      return;
    }
    this.scrollCarry += Math.max(-1, Math.min(1, depth / EDGE_PX)) * SCROLL_PX_PER_MS * elapsed;
    const step = Math.trunc(this.scrollCarry);
    if (step === 0) return;
    this.scrollCarry -= step;
    const before = list.scrollTop;
    list.scrollTop += step;
    // Le contenu a bougé sous le pointeur : on replace l'élément glissé.
    if (list.scrollTop !== before) this.onMove(this.pointer);
  };
}

/** Clavier (↑ ↓ sur une poignée) : `items` avec `item` monté ou descendu d'un cran,
 *  ou null s'il est déjà au bout. */
export function shifted<T>(items: T[], item: T, direction: -1 | 1): T[] | null {
  const from = items.indexOf(item);
  const to = from + direction;
  if (from < 0 || to < 0 || to >= items.length) return null;
  const next = [...items];
  [next[from], next[to]] = [next[to], next[from]];
  return next;
}
