const pad = (n: number) => String(n).padStart(2, '0');

/** 8 254 000 ms → "02:17:34" */
export function formatClock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  return `${pad(hours)}:${pad(minutes)}:${pad(total % 60)}`;
}

/** 20 040 000 ms → "5h34" */
export function formatHm(ms: number): string {
  const totalMinutes = Math.max(0, Math.floor(ms / 60_000));
  return `${Math.floor(totalMinutes / 60)}h${pad(totalMinutes % 60)}`;
}

const dayFormat = new Intl.DateTimeFormat('fr-FR', {
  weekday: 'short',
  day: 'numeric',
  month: 'short',
});

/** → "ven. 6 nov." */
export function formatDay(ms: number): string {
  return dayFormat.format(ms);
}

const longDayFormat = new Intl.DateTimeFormat('fr-FR', {
  weekday: 'long',
  day: 'numeric',
  month: 'long',
  year: 'numeric',
});

/** "2026-11-06" → "vendredi 6 novembre 2026" */
export function formatLongDay(key: string): string {
  return longDayFormat.format(dateFromKey(key));
}

/** "2026-11-06" → "ven. 6 nov." */
export function formatShortDay(key: string): string {
  return dayFormat.format(dateFromKey(key));
}

/** Date locale → "2026-11-06" (même format que le cœur Rust). */
export function dayKey(date: Date): string {
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/** "2026-11-06" → Date à midi, heure locale (évite les surprises des changements d'heure). */
export function dateFromKey(key: string): Date {
  const [year, month, day] = key.split('-').map(Number);
  return new Date(year, month - 1, day, 12);
}
