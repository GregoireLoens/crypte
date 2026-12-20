import "@testing-library/jest-dom/vitest";
import { afterEach, vi } from "vitest";
import { cleanup } from "@testing-library/svelte";
import { GlobalFonts } from "@napi-rs/canvas";
import { existsSync } from "node:fs";
import path from "node:path";

// Permet à axe de reconnaître les ligatures Material Symbols au lieu de les
// analyser comme du texte visible dans les boutons à icône.
const fontPath = [
  path.resolve(process.cwd(), "static/fonts/material-symbols-rounded.woff2"),
  path.resolve(process.cwd(), "app/static/fonts/material-symbols-rounded.woff2"),
].find((candidate) => existsSync(candidate));
if (!fontPath) throw new Error("Police Material Symbols introuvable pour les tests");
GlobalFonts.registerFromPath(fontPath, "Material Symbols Rounded");
const iconFontStyle = document.createElement("style");
iconFontStyle.textContent =
  '.material-symbols-rounded { font-family: "Material Symbols Rounded"; }';
document.head.appendChild(iconFontStyle);

afterEach(() => {
  cleanup();
});

// Polyfills minimaux pour <dialog> (jsdom n'implémente pas showModal/close).
if (typeof HTMLDialogElement !== "undefined") {
  HTMLDialogElement.prototype.showModal = function showModal() {
    this.setAttribute("open", "");
  };
  HTMLDialogElement.prototype.close = function close() {
    if (!this.hasAttribute("open")) return;
    this.removeAttribute("open");
    this.dispatchEvent(new Event("close"));
  };
}

Object.defineProperty(window, "matchMedia", {
  writable: true,
  configurable: true,
  value: vi.fn().mockImplementation((query: string) => ({
    matches: false,
    media: query,
    onchange: null,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
    addListener: vi.fn(),
    removeListener: vi.fn(),
    dispatchEvent: vi.fn(),
  })),
});
