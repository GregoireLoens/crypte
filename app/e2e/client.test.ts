import { describe, expect, it } from "vitest";
import type { Client } from "webdriver";

import { Browser } from "./client.ts";

const browser = () => new Browser({} as unknown as Client);

function staleElementError(): Error {
  const error = new Error("WebDriverError: nœud remplacé");
  error.name = "stale element reference";
  return error;
}

describe("Browser.waitUntil", () => {
  it("réessaie une référence d'élément périmée", async () => {
    let attempts = 0;

    await browser().waitUntil(
      async () => {
        attempts += 1;
        if (attempts === 1) {
          throw staleElementError();
        }
        return true;
      },
      { timeout: 250, interval: 1 },
    );

    expect(attempts).toBe(2);
  });

  it("ne masque pas les autres erreurs WebDriver", async () => {
    let attempts = 0;

    await expect(
      browser().waitUntil(
        async () => {
          attempts += 1;
          throw new Error("erreur WebDriver distincte");
        },
        { timeout: 250, interval: 1 },
      ),
    ).rejects.toThrow("erreur WebDriver distincte");
    expect(attempts).toBe(1);
  });

  it("expire si la référence reste périmée", async () => {
    await expect(
      browser().waitUntil(
        async () => {
          throw staleElementError();
        },
        { timeout: 20, interval: 1, timeoutMsg: "élément toujours absent" },
      ),
    ).rejects.toThrow("élément toujours absent");
  });
});
