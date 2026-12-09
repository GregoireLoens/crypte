// Schémas de couleur du design system Crypte (six schémas, trois clairs /
// trois sombres), appliqués via `data-scheme` / `data-mode` sur <html> et
// persistés dans localStorage. Voir design/tokens.css.

export interface Scheme {
  id: string;
  label: string;
  mode: "light" | "dark";
}

export const SCHEMES: readonly Scheme[] = [
  { id: "calcaire", label: "Calcaire", mode: "light" },
  { id: "brume", label: "Brume", mode: "light" },
  { id: "argile", label: "Argile", mode: "light" },
  { id: "encre", label: "Encre", mode: "dark" },
  { id: "basalte", label: "Basalte", mode: "dark" },
  { id: "nocturne", label: "Nocturne", mode: "dark" },
];

const KEY = "crypte-scheme";
// Ancienne clé clair/sombre, migrée une fois vers les schémas équivalents.
const LEGACY_KEY = "crypte-theme";
const LEGACY_MAP: Record<string, string> = { light: "calcaire", dark: "encre" };

function isScheme(id: string | null | undefined): id is string {
  return id !== null && SCHEMES.some((s) => s.id === id);
}

function resolveInitialScheme(): string {
  const saved = localStorage.getItem(KEY);
  if (isScheme(saved)) return saved;

  const legacy = LEGACY_MAP[localStorage.getItem(LEGACY_KEY) ?? ""];
  if (legacy) return legacy;

  return window.matchMedia("(prefers-color-scheme: dark)").matches
    ? "encre"
    : "calcaire";
}

export function initTheme(): void {
  applyScheme(resolveInitialScheme());
  localStorage.removeItem(LEGACY_KEY);
}

export function currentScheme(): string {
  const applied = document.documentElement.dataset.scheme;
  return isScheme(applied) ? applied : resolveInitialScheme();
}

export function setScheme(id: string): void {
  if (isScheme(id)) applyScheme(id);
}

function applyScheme(id: string): void {
  const scheme = SCHEMES.find((s) => s.id === id) ?? SCHEMES[0];
  const root = document.documentElement;
  root.dataset.scheme = scheme.id;
  root.dataset.mode = scheme.mode;
  localStorage.setItem(KEY, scheme.id);
}
