import { setTimeout as delay } from "node:timers/promises";
import WebDriver, { type Client, type RemoteConfig } from "webdriver";

// Le paquet webdriver expose le protocole W3C, pas les raccourcis de haut
// niveau. Cette couche conserve uniquement les opérations utilisées par le
// harnais E2E et évite ainsi les dépendances inutiles.
export type Capabilities = RemoteConfig["capabilities"];

const ELEMENT_KEY = "element-6066-11e4-a52e-4f735466cecf" as const;
type ElementReference = { [ELEMENT_KEY]: string };

type WaitOptions = {
  timeout?: number;
  interval?: number;
  timeoutMsg?: string;
};

function isStaleElementError(error: unknown): boolean {
  return (
    error instanceof Error &&
    (error.name === "stale element reference" ||
      error.message.includes("stale element reference"))
  );
}

export const Key = {
  Ctrl: "\uE009",
  NULL: "\uE000",
} as const;

export class Element {
  constructor(
    private readonly client: Client,
    readonly reference: ElementReference,
  ) {}

  private get id(): string {
    return this.reference[ELEMENT_KEY];
  }

  async isDisplayed(): Promise<boolean> {
    return await this.client.isElementDisplayed(this.id);
  }

  async scrollIntoView(): Promise<void> {
    await this.client.executeScript(
      "arguments[0].scrollIntoView({ block: 'start', inline: 'nearest' });",
      [this.reference],
    );
  }

  async clearValue(): Promise<void> {
    await this.client.elementClear(this.id);
  }

  async setValue(value: string): Promise<void> {
    await this.client.elementSendKeys(this.id, value);
  }

  async click(): Promise<void> {
    await this.client.elementClick(this.id);
  }

  async $(selector: string): Promise<Element> {
    const reference = await this.client.findElementFromElement(
      this.id,
      "css selector",
      selector,
    );
    return new Element(this.client, reference);
  }
}

export class Browser {
  constructor(private readonly client: Client) {}

  async setWindowSize(width: number, height: number): Promise<void> {
    await this.client.setWindowRect(null, null, width, height);
  }

  async deleteSession(): Promise<void> {
    await this.client.deleteSession();
  }

  async $$(selector: string): Promise<Element[]> {
    const references = await this.client.findElements("css selector", selector);
    return references.map((reference) => new Element(this.client, reference));
  }

  async execute<T>(script: (...args: any[]) => T, ...args: any[]): Promise<T> {
    const serialized = args.map((argument) =>
      argument instanceof Element ? argument.reference : argument,
    );
    return (await this.client.executeScript(
      `return (${script.toString()}).apply(null, arguments);`,
      serialized,
    )) as T;
  }

  async waitUntil(
    condition: () => Promise<boolean>,
    {
      timeout = 15_000,
      interval = 100,
      timeoutMsg = "Condition WebDriver non satisfaite.",
    }: WaitOptions = {},
  ): Promise<void> {
    const deadline = Date.now() + timeout;
    while (Date.now() <= deadline) {
      try {
        if (await condition()) return;
      } catch (error) {
        // Svelte peut remplacer un élément entre sa recherche et sa lecture.
        // Seule cette course est réessayée ; les autres erreurs restent fatales.
        if (!isStaleElementError(error)) throw error;
      }
      const remaining = deadline - Date.now();
      if (remaining <= 0) break;
      await delay(Math.min(interval, remaining));
    }
    throw new Error(timeoutMsg);
  }

  async keys(value: string | string[]): Promise<void> {
    const sequence = (Array.isArray(value) ? value : [value]).flatMap((keys) =>
      Array.from(keys),
    );
    const actions = [
      ...sequence.map((key) => ({ type: "keyDown", value: key })),
      { type: "pause", duration: 10 },
      ...sequence.map((key) => ({ type: "keyUp", value: key })),
    ];
    await this.client.performActions([
      { type: "key", id: "keyboard", actions },
    ]);
  }
}

interface RemoteOptions {
  hostname: string;
  port: number;
  capabilities: Capabilities;
}

export async function remote({
  hostname,
  port,
  capabilities,
}: RemoteOptions): Promise<Browser> {
  const client = await WebDriver.newSession({
    protocol: "http",
    hostname,
    port,
    path: "/",
    logLevel: "silent",
    connectionRetryTimeout: 30_000,
    connectionRetryCount: 0,
    capabilities,
  });
  return new Browser(client);
}
