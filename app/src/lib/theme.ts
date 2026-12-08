// Thème clair/sombre persisté dans localStorage.

const KEY = "crypte-theme";

export function initTheme(): void {
  const saved = localStorage.getItem(KEY);
  if (saved === "dark" || saved === "light") {
    applyTheme(saved);
  } else if (window.matchMedia("(prefers-color-scheme: dark)").matches) {
    applyTheme("dark");
  }
}

export function toggleTheme(): void {
  const next = document.documentElement.classList.contains("dark")
    ? "light"
    : "dark";
  applyTheme(next);
  localStorage.setItem(KEY, next);
}

function applyTheme(theme: "dark" | "light"): void {
  document.documentElement.classList.toggle("dark", theme === "dark");
}