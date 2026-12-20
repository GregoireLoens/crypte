// Petits utilitaires d'affichage partagés par la liste et le détail.

/** Initiales (1 ou 2 lettres) utilisées dans les pastilles d'entrée. */
export function initials(title: string | null | undefined): string {
  const words = String(title || "")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (words.length === 0) return "?";
  if (words.length === 1) return words[0].slice(0, 1).toUpperCase();
  return (words[0].slice(0, 1) + words[1].slice(0, 1)).toUpperCase();
}

function hashString(value: string): number {
  let hash = 0;
  for (let index = 0; index < value.length; index += 1) {
    hash = ((hash << 5) - hash + value.charCodeAt(index)) | 0;
  }
  return Math.abs(hash);
}

/** Couleur de pastille stable (0 à 3) pour une entrée. */
export function toneFor(seed: string | null | undefined): number {
  return hashString(String(seed || "")) % 4;
}

function normalizeUrl(raw: string): string {
  const value = raw.trim();
  if (!value) return "";
  if (/^https?:\/\//i.test(value)) return value;
  if (/^(localhost|(\d{1,3}\.){3}\d{1,3})(:\d+)?(\/.*)?$/i.test(value)) {
    return `http://${value}`;
  }
  return `https://${value}`;
}

/** Nom de domaine lisible à partir d'une URL (ou chaîne vide). */
export function domainFromUrl(raw: string | null | undefined): string {
  const value = String(raw || "").trim();
  if (!value) return "";
  try {
    return new URL(normalizeUrl(value)).hostname.replace(/^www\./, "");
  } catch {
    return value;
  }
}

/** URL http(s) sûre pour un lien, ou `null` si le schéma n'est pas autorisé. */
export function safeHttpUrl(raw: string | null | undefined): string | null {
  const value = String(raw || "").trim();
  if (!value) return null;
  try {
    const url = new URL(normalizeUrl(value));
    return url.protocol === "http:" || url.protocol === "https:"
      ? url.toString()
      : null;
  } catch {
    return null;
  }
}

const relativeFormatter = new Intl.RelativeTimeFormat("fr-FR", {
  numeric: "auto",
});
const decimalFormatter = new Intl.NumberFormat("fr-FR", {
  maximumFractionDigits: 1,
});

/** Taille en unités binaires, avec repli lisible pour une valeur invalide. */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "—";
  if (bytes < 1024) return `${decimalFormatter.format(bytes)} o`;
  const units = ["Ko", "Mio", "Gio", "Tio"];
  let value = bytes;
  let unit = -1;
  do {
    value /= 1024;
    unit += 1;
  } while (value >= 1024 && unit < units.length - 1);
  return `${decimalFormatter.format(value)} ${units[unit]}`;
}

/** Timestamp ISO UTC extrait d'un instantané, ou `null` si le nom est invalide. */
export function backupDateTime(name: string): string | null {
  const match = name.match(
    /\.(\d{4})-(\d{2})-(\d{2})-(\d{2})(\d{2})(\d{2})(?:-\d+)?\.bak$/,
  );
  if (!match) return null;
  const [, year, month, day, hour, minute, second] = match;
  const iso = `${year}-${month}-${day}T${hour}:${minute}:${second}Z`;
  const date = new Date(iso);
  if (
    Number.isNaN(date.getTime()) ||
    date.getUTCFullYear() !== Number(year) ||
    date.getUTCMonth() + 1 !== Number(month) ||
    date.getUTCDate() !== Number(day) ||
    date.getUTCHours() !== Number(hour) ||
    date.getUTCMinutes() !== Number(minute) ||
    date.getUTCSeconds() !== Number(second)
  ) {
    return null;
  }
  return iso;
}

/** Date d'un instantané affichée explicitement en UTC. */
export function formatBackupLabel(name: string): string {
  const iso = backupDateTime(name);
  if (!iso) return name;
  const [date, time] = iso.split("T");
  const [year, month, day] = date.split("-");
  return `${day}/${month}/${year} à ${time.slice(0, 8)} UTC`;
}

/** Date relative en français depuis un timestamp Unix (secondes). */
export function relativeDate(
  seconds: number | null | undefined,
  now = Date.now(),
): string {
  if (
    seconds === null ||
    seconds === undefined ||
    !Number.isFinite(seconds) ||
    seconds <= 0
  ) {
    return "Jamais";
  }
  const date = new Date(seconds * 1000);
  const diffSeconds = Math.round((date.getTime() - now) / 1000);
  const abs = Math.abs(diffSeconds);
  if (abs < 60) return "à l’instant";
  // Troncature vers zéro : évite « 60 minutes » et « 24 heures » aux frontières.
  if (abs < 3600) return relativeFormatter.format(Math.trunc(diffSeconds / 60), "minute");
  if (abs < 86400) return relativeFormatter.format(Math.trunc(diffSeconds / 3600), "hour");
  if (abs < 2_592_000) {
    return relativeFormatter.format(Math.trunc(diffSeconds / 86400), "day");
  }
  return date.toLocaleDateString("fr-FR", {
    day: "numeric",
    month: "long",
    year: "numeric",
  });
}
