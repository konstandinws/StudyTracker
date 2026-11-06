// Période affichée dans l'historique : les N derniers mois, ou une année entière.
import { dateFromKey, dayKey } from './format';

export type HistoryPeriod = { kind: 'months'; months: 3 | 6 | 12 } | { kind: 'year'; year: number };

export const MONTH_CHOICES = [3, 6, 12] as const;
export const DEFAULT_PERIOD: HistoryPeriod = { kind: 'months', months: 12 };

/** Premier et dernier jour inclus de la période ("2026-08-07", "2026-11-06"). */
export function periodBounds(period: HistoryPeriod, today: string): { from: string; to: string } {
  if (period.kind === 'months') {
    const from = dateFromKey(today);
    from.setMonth(from.getMonth() - period.months);
    from.setDate(from.getDate() + 1);
    return { from: dayKey(from), to: today };
  }
  const isCurrentYear = period.year === dateFromKey(today).getFullYear();
  return {
    from: `${period.year}-01-01`,
    to: isCurrentYear ? today : `${period.year}-12-31`,
  };
}

/** → "sur les 3 derniers mois", "en 2025" */
export function periodLabel(period: HistoryPeriod): string {
  return period.kind === 'months' ? `sur les ${period.months} derniers mois` : `en ${period.year}`;
}

export function samePeriod(a: HistoryPeriod, b: HistoryPeriod): boolean {
  return a.kind === 'months'
    ? b.kind === 'months' && a.months === b.months
    : b.kind === 'year' && a.year === b.year;
}

const STORAGE_KEY = 'history-period';

/** Dernière période choisie (retenue sur cet ordinateur). */
export function loadPeriod(): HistoryPeriod {
  try {
    const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null');
    if (saved?.kind === 'months' && MONTH_CHOICES.includes(saved.months)) return saved;
    if (saved?.kind === 'year' && Number.isInteger(saved.year)) return saved;
  } catch {
    // valeur absente ou illisible : période par défaut
  }
  return DEFAULT_PERIOD;
}

export function savePeriod(period: HistoryPeriod) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(period));
  } catch {
    // stockage indisponible : la période sera oubliée au prochain lancement
  }
}
