import { describe, expect, it } from "vitest";
import { domainFromUrl, initials, toneFor } from "./format";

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
});
