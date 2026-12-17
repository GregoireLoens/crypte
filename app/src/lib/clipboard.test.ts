import { beforeEach, describe, expect, it, vi } from "vitest";

const { writeText, clear } = vi.hoisted(() => ({
  writeText: vi.fn(),
  clear: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
  writeText,
  clear,
}));

import {
  clearClipboardNow,
  clipboardClearSeconds,
  copyWithAutoClear,
  setClipboardClearSeconds,
} from "./clipboard";

describe("presse-papiers", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    writeText.mockReset().mockResolvedValue(undefined);
    clear.mockReset().mockResolvedValue(undefined);
    setClipboardClearSeconds(20);
  });

  it("borne le délai configurable entre 5 et 120 secondes", () => {
    setClipboardClearSeconds(1);
    expect(clipboardClearSeconds()).toBe(5);
    setClipboardClearSeconds(500);
    expect(clipboardClearSeconds()).toBe(120);
    setClipboardClearSeconds(Number.NaN);
    expect(clipboardClearSeconds()).toBe(120);
    setClipboardClearSeconds(30);
    expect(clipboardClearSeconds()).toBe(30);
  });

  it("copie puis efface le presse-papiers après le délai configuré", async () => {
    setClipboardClearSeconds(10);
    await copyWithAutoClear("secret");
    expect(writeText).toHaveBeenCalledWith("secret");
    expect(clear).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(9_999);
    expect(clear).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(clear).toHaveBeenCalledTimes(1);
  });

  it("une nouvelle copie réinitialise le minuteur", async () => {
    setClipboardClearSeconds(20);
    await copyWithAutoClear("premier");
    await vi.advanceTimersByTimeAsync(15_000);
    await copyWithAutoClear("second");
    await vi.advanceTimersByTimeAsync(15_000);
    expect(clear).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(5_000);
    expect(clear).toHaveBeenCalledTimes(1);
  });

  it("clearClipboardNow efface immédiatement et annule le minuteur", async () => {
    setClipboardClearSeconds(20);
    await copyWithAutoClear("secret");
    await clearClipboardNow();
    expect(clear).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(60_000);
    expect(clear).toHaveBeenCalledTimes(1);
  });

  it("ignore une erreur du presse-papiers au nettoyage", async () => {
    clear.mockRejectedValueOnce(new Error("indisponible"));
    await expect(clearClipboardNow()).resolves.toBeUndefined();
  });
});
