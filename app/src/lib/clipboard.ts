// Copie dans le presse-papiers avec effacement automatique configurable.

import { writeText, clear } from "@tauri-apps/plugin-clipboard-manager";

const DEFAULT_CLEAR_AFTER_MS = 20_000;
let clearAfterMs = DEFAULT_CLEAR_AFTER_MS;
let clearTimer: ReturnType<typeof setTimeout> | null = null;

/** Configure le délai d'effacement automatique (5 à 120 secondes). */
export function setClipboardClearSeconds(seconds: number): void {
  if (!Number.isFinite(seconds)) return;
  const clamped = Math.min(120, Math.max(5, Math.round(seconds)));
  clearAfterMs = clamped * 1000;
}

/** Délai d'effacement courant, en secondes. */
export function clipboardClearSeconds(): number {
  return Math.round(clearAfterMs / 1000);
}

/** Efface immédiatement le presse-papiers et annule le minuteur en cours. */
export async function clearClipboardNow(): Promise<void> {
  if (clearTimer) {
    clearTimeout(clearTimer);
    clearTimer = null;
  }
  try {
    await clear();
  } catch {
    // presse-papiers déjà vide/indisponible : on ignore
  }
}

/** Copie `text` et vide le presse-papiers après le délai configuré. */
export async function copyWithAutoClear(text: string): Promise<void> {
  await writeText(text);
  if (clearTimer) clearTimeout(clearTimer);
  clearTimer = setTimeout(async () => {
    try {
      await clear();
    } catch {
      // presse-papiers déjà pris par une autre app : on ignore
    }
    clearTimer = null;
  }, clearAfterMs);
}
