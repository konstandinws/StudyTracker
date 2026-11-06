const pad = (n: number) => String(n).padStart(2, '0');

/** 8 254 000 ms → "02:17:34" */
export function formatClock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  return `${pad(hours)}:${pad(minutes)}:${pad(total % 60)}`;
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
