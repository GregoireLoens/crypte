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

/** Date relative en français depuis un timestamp Unix (secondes). */
export function relativeDate(seconds: number | null | undefined): string {
  if (!seconds) return "Jamais";
  const date = new Date(seconds * 1000);
  const diffSeconds = Math.round((date.getTime() - Date.now()) / 1000);
  const abs = Math.abs(diffSeconds);
  if (abs < 60) return "à l’instant";
  if (abs < 3600) return relativeFormatter.format(Math.round(diffSeconds / 60), "minute");
  if (abs < 86400) return relativeFormatter.format(Math.round(diffSeconds / 3600), "hour");
  if (abs < 2_592_000) {
    return relativeFormatter.format(Math.round(diffSeconds / 86400), "day");
  }
  return date.toLocaleDateString("fr-FR", {
    day: "numeric",
    month: "long",
    year: "numeric",
  });
}
