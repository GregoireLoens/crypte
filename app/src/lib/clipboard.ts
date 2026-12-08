// Copie dans le presse-papiers avec effacement automatique.

import { writeText, clear } from "@tauri-apps/plugin-clipboard-manager";

const CLEAR_AFTER_MS = 20_000;

let clearTimer: ReturnType<typeof setTimeout> | null = null;

/** Copie `text` et vide le presse-papiers après 20 s (sauf nouvelle copie). */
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
  }, CLEAR_AFTER_MS);
}