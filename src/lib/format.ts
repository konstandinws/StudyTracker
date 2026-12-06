const pad = (n: number) => String(n).padStart(2, '0');

/** 8 254 000 ms → "02:17:34" */
export function formatClock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  return `${pad(hours)}:${pad(minutes)}:${pad(total % 60)}`;
}

/** Position dans une vidéo : 83 000 ms → "1:23", 3 723 000 ms → "1:02:03". */
export function formatMedia(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = pad(total % 60);
  return hours > 0 ? `${hours}:${pad(minutes)}:${seconds}` : `${minutes}:${seconds}`;
}

/** 1 heure ou plus → "1h24", "5h04" ; moins d'une heure → "20m", "34m". */
export function formatHm(ms: number): string {
  const totalMinutes = Math.max(0, Math.floor(ms / 60_000));
  const hours = Math.floor(totalMinutes / 60);
  const minutes = totalMinutes % 60;
  return hours > 0 ? `${hours}h${pad(minutes)}` : `${minutes}m`;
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

const dateFormat = new Intl.DateTimeFormat('fr-FR', {
  day: 'numeric',
  month: 'long',
  year: 'numeric',
});

/** → "7 novembre 2026" */
export function formatDate(ms: number): string {
  return dateFormat.format(ms);
}

/** ("2026-09-07", "2026-09-30") → "7–30 septembre 2026" */
export function formatDateRange(from: string, to: string): string {
  return dateFormat.formatRange(dateFromKey(from), dateFromKey(to));
}

const monthFormat = new Intl.DateTimeFormat('fr-FR', { month: 'long', year: 'numeric' });

/** "2026-11-06" → "novembre 2026" */
export function formatMonth(key: string): string {
  return monthFormat.format(dateFromKey(key));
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

/** ("2026-11-28", 3) → "2026-12-01" */
export function addDays(key: string, days: number): string {
  const date = dateFromKey(key);
  date.setDate(date.getDate() + days);
  return dayKey(date);
}

/** Lundi de la semaine du jour : "2026-12-05" → "2026-11-30". */
export function mondayOf(key: string): string {
  return addDays(key, -((dateFromKey(key).getDay() + 6) % 7));
}

const weekFormat = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'short' });
const weekYearFormat = new Intl.DateTimeFormat('fr-FR', {
  day: 'numeric',
  month: 'short',
  year: 'numeric',
});

/** Du lundi au dimanche → "16–22 nov.", "30 nov. – 6 déc.", "29 déc. 2025 – 4 janv. 2026".
 *  L'année n'apparaît que si elle n'est pas `currentYear`. */
export function formatWeek(from: string, to: string, currentYear: number): string {
  const start = dateFromKey(from);
  const end = dateFromKey(to);
  const sameYear = start.getFullYear() === currentYear && end.getFullYear() === currentYear;
  return (sameYear ? weekFormat : weekYearFormat).formatRange(start, end);
}
