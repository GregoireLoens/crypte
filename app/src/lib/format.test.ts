import { describe, expect, it } from "vitest";
import {
  backupDateTime,
  domainFromUrl,
  formatBackupLabel,
  formatBytes,
  initials,
  relativeDate,
  toneFor,
} from "./format";

describe("format", () => {
  it("calcule les initiales (1 ou 2 lettres)", () => {
    expect(initials("GitHub")).toBe("G");
    expect(initials("Compte banque")).toBe("CB");
    expect(initials("  ")).toBe("?");
    expect(initials(null)).toBe("?");
  });

  it("associe une couleur de pastille stable", () => {
    expect(toneFor("github")).toBe(toneFor("github"));
    for (let i = 0; i < 20; i += 1) {
      const tone = toneFor(`entrée-${i}`);
      expect(tone).toBeGreaterThanOrEqual(0);
      expect(tone).toBeLessThanOrEqual(3);
    }
  });

  it("extrait un domaine lisible d'une URL", () => {
    expect(domainFromUrl("https://www.github.com/login")).toBe("github.com");
    expect(domainFromUrl("github.com")).toBe("github.com");
    expect(domainFromUrl("http://localhost:1420/x")).toBe("localhost");
    expect(domainFromUrl("")).toBe("");
    expect(domainFromUrl(null)).toBe("");
  });

  it("formate les tailles en unités binaires", () => {
    expect(formatBytes(0)).toBe("0 o");
    expect(formatBytes(1023)).toBe("1\u202f023 o");
    expect(formatBytes(1024)).toBe("1 Ko");
    expect(formatBytes(1536)).toBe("1,5 Ko");
    expect(formatBytes(1024 * 1024)).toBe("1 Mio");
    expect(formatBytes(1024 * 1024 * 1024)).toBe("1 Gio");
    expect(formatBytes(-1)).toBe("—");
    expect(formatBytes(Number.NaN)).toBe("—");
    expect(formatBytes(Number.POSITIVE_INFINITY)).toBe("—");
  });

  it("formate les sauvegardes en UTC et rejette les dates invalides", () => {
    const name = "coffre.kdbx.2026-12-17-153000.bak";
    expect(formatBackupLabel(name)).toBe("17/12/2026 à 15:30:00 UTC");
    expect(backupDateTime(name)).toBe("2026-12-17T15:30:00Z");
    expect(formatBackupLabel("coffre.kdbx.2026-12-17-153000-2.bak")).toBe(
      "17/12/2026 à 15:30:00 UTC",
    );
    const invalid = "coffre.kdbx.2026-02-30-153000.bak";
    expect(formatBackupLabel(invalid)).toBe(invalid);
    expect(backupDateTime(invalid)).toBeNull();
  });

  it("gère les dates relatives et leurs frontières avec une horloge injectée", () => {
    const now = 1_700_000_000_000;
    const seconds = now / 1000;
    expect(relativeDate(seconds, now)).toBe("à l’instant");
    expect(relativeDate(seconds + 60, now)).toContain("1 minute");
    expect(relativeDate(seconds + 3599, now)).toContain("59 minutes");
    expect(relativeDate(seconds + 3599, now)).not.toContain("60 minutes");
    expect(relativeDate(seconds + 3600, now)).toContain("1 heure");
    expect(relativeDate(seconds + 86399, now)).toContain("23 heures");
    expect(relativeDate(seconds + 86399, now)).not.toContain("24 heures");
    expect(relativeDate(seconds - 60, now)).toContain("1 minute");
    expect(relativeDate(null, now)).toBe("Jamais");
    expect(relativeDate(Number.NaN, now)).toBe("Jamais");
  });
});
