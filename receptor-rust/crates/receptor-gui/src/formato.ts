// Formatação para exibição, igual à da TUI.

/** HH:MM:SS.mmm de um carimbo ISO como 2026-10-19T18:33:44.328-03:00. */
export function horaMs(iso: string): string {
  return iso.charAt(19) === "." ? iso.slice(11, 23) : iso.slice(11, 19) || iso;
}

/** Bytes em B/KB/MB/GB. */
export function humano(bytes: number): string {
  const KB = 1024;
  const MB = KB * 1024;
  const GB = MB * 1024;
  if (bytes >= GB) return `${(bytes / GB).toFixed(1)} GB`;
  if (bytes >= MB) return `${Math.round(bytes / MB)} MB`;
  if (bytes >= KB) return `${Math.round(bytes / KB)} KB`;
  return `${bytes} B`;
}

/** Tempo decorrido em HH:MM:SS. */
export function decorrido(segundos: number): string {
  const p = (n: number) => String(Math.floor(n)).padStart(2, "0");
  return `${p(segundos / 3600)}:${p((segundos / 60) % 60)}:${p(segundos % 60)}`;
}
