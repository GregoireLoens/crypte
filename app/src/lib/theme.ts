// Schémas de couleur du design system Crypte. Depuis la refonte du
// 2026-12-10, le design system ne conserve que deux schémas canoniques
// (calcaire en clair, encre en sombre) : les variantes brume / argile /
// basalte / nocturne ont été retirées et sont migrées vers leur équivalent.
// Voir design/tokens.css.

export interface Scheme {
  id: string;
  label: string;
  mode: "light" | "dark";
}

export const SCHEMES: readonly Scheme[] = [
  { id: "calcaire", label: "Clair", mode: "light" },
  { id: "encre", label: "Sombre", mode: "dark" },
];

const KEY = "crypte-scheme";
// Clé historique clair/sombre, et schémas retirés lors de la refonte.
const LEGACY_KEY = "crypte-theme";
const LEGACY_MAP: Record<string, string> = {
  light: "calcaire",
  dark: "encre",
  brume: "calcaire",
  argile: "calcaire",
  basalte: "encre",
  nocturne: "encre",
};

export const SCHEME_EVENT = "crypte-scheme-change";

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
  const saved = localStorage.getItem(KEY);
  const legacy = isScheme(saved) ? null : LEGACY_MAP[saved ?? ""];
  applyScheme(legacy ?? resolveInitialScheme());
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
  window.dispatchEvent(
    new CustomEvent(SCHEME_EVENT, { detail: scheme.id }),
  );
}
