// Animation de déplacement dans les listes.
import { cubicOut } from 'svelte/easing';

/**
 * Comme `flip` de Svelte, mais sans étirer l'élément quand sa taille change
 * (un dossier qui s'ouvre, la barre de défilement qui apparaît) : il glisse
 * seulement de son ancienne place à la nouvelle.
 */
export function move(
  _node: Element,
  { from, to }: { from: DOMRect; to: DOMRect },
  { duration = 160 }: { duration?: number } = {},
) {
  const dx = from.left - to.left;
  const dy = from.top - to.top;
  return {
    duration: dx === 0 && dy === 0 ? 0 : duration,
    easing: cubicOut,
    css: (_t: number, u: number) => `transform: translate(${u * dx}px, ${u * dy}px);`,
  };
}
