// Dossiers (projets) ouverts dans la liste des tâches, retenus sur cet ordinateur.

const STORAGE_KEY = 'open-projects';

export function loadOpenProjects(): number[] {
  try {
    const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '[]');
    if (Array.isArray(saved)) return saved.filter((id) => Number.isInteger(id));
  } catch {
    // valeur absente ou illisible : tous les dossiers fermés
  }
  return [];
}

export function saveOpenProjects(ids: number[]) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(ids));
  } catch {
    // stockage indisponible : les dossiers seront refermés au prochain lancement
  }
}
