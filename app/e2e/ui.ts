import { Key, type Browser } from "webdriverio";

type Element = WebdriverIO.Element;

// WebKitGTK renvoie parfois une chaîne vide via l'endpoint `getText`.
// `execute` lit le même texte dans la WebView et reste fiable avec Tauri.
async function textOf(browser: Browser, element: Element): Promise<string> {
  return await browser.execute(
    (node: HTMLElement) => node.textContent ?? "",
    element,
  );
}

export const selectors = {
  password: "#pw",
  lockSubmit: "form.lock-form button[type='submit']",
  lockAlert: "form.lock-form [role='alert']",
  vaultName: ".vault-name",
  app: ".app",
  listCount: ".list-count",
  entryItem: ".entry-item",
  entryName: ".entry-name",
  detailPane: ".detail-pane",
  detailScrim: ".detail-scrim.is-open",
  backToList: ".detail-mobilebar button[aria-label='Retour à la liste']",
  detailTitle: ".detail-title",
  vaultMeta: ".vault-card__meta",
  newEntry: "button[aria-label='Nouvelle entrée']",
  editor: "dialog[open][aria-labelledby='entry-editor-title']",
  editorSubmit: "dialog[open] .dialog__actions button[type='submit']",
  editEntry:
    ".detail-toolbar__actions button[aria-label='Modifier l’entrée']",
  revealPassword:
    ".detail-pane button[aria-label='Afficher le mot de passe']",
  hidePassword: ".detail-pane button[aria-label='Masquer le mot de passe']",
  lockVault: "button[aria-label='Verrouiller le coffre']",
  search: "#search-input",
  clearSearch: "button[aria-label='Effacer la recherche']",
} as const;

async function isVisibleInViewport(
  browser: Browser,
  element: Element,
): Promise<boolean> {
  if (!(await element.isDisplayed())) return false;
  return await browser.execute((node: HTMLElement) => {
    const rect = node.getBoundingClientRect();
    return (
      rect.width > 0 &&
      rect.height > 0 &&
      rect.bottom > 0 &&
      rect.top < window.innerHeight &&
      rect.right > 0 &&
      rect.left < window.innerWidth
    );
  }, element);
}

export async function waitForDisplayed(
  browser: Browser,
  selector: string,
  timeout = 15_000,
): Promise<Element> {
  let visible: Element | undefined;
  await browser.waitUntil(
    async () => {
      for (const element of await browser.$$(selector)) {
        if (await isVisibleInViewport(browser, element)) {
          visible = element;
          return true;
        }
      }
      return false;
    },
    {
      timeout,
      interval: 100,
      timeoutMsg: `Élément non visible après ${timeout} ms : ${selector}`,
    },
  );
  if (!visible) throw new Error(`Élément non visible : ${selector}`);
  return visible;
}

export async function waitForAbsent(
  browser: Browser,
  selector: string,
  timeout = 15_000,
): Promise<void> {
  await browser.waitUntil(
    async () => (await browser.$$(selector)).length === 0,
    {
      timeout,
      interval: 100,
      timeoutMsg: `Élément encore présent après ${timeout} ms : ${selector}`,
    },
  );
}

// `expected` ne doit jamais être un mot de passe : ce helper est destiné aux
// libellés publics et ne doit pas être détourné pour assertions secrètes.
export async function waitForText(
  browser: Browser,
  selector: string,
  expected: string,
  timeout = 15_000,
): Promise<void> {
  await browser.waitUntil(
    async () => {
      const elements = await browser.$$(selector);
      for (const element of elements) {
        if ((await textOf(browser, element)).includes(expected)) return true;
      }
      return false;
    },
    {
      timeout,
      interval: 100,
      timeoutMsg: `Texte public attendu absent de ${selector} après ${timeout} ms`,
    },
  );
}

export async function click(
  browser: Browser,
  selector: string,
): Promise<void> {
  const element = await waitForDisplayed(browser, selector);
  await element.scrollIntoView();
  // L'endpoint de clic de WebKitGTK est intermittent avec Wry. On vérifie
  // d'abord l'actionabilité dans la page, puis on déclenche le vrai gestionnaire
  // DOM. Un recouvrement réel ou une cible hors viewport reste une erreur.
  const diagnostics = await browser.execute((node: HTMLElement) => {
    const rect = node.getBoundingClientRect();
    const top = document.elementFromPoint(
      rect.left + rect.width / 2,
      rect.top + rect.height / 2,
    );
    const outside =
      rect.bottom < 0 ||
      rect.top > window.innerHeight ||
      rect.right < 0 ||
      rect.left > window.innerWidth;
    return {
      reachable:
        !outside && (top === node || (top !== null && node.contains(top))),
      outside,
      rect: {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        bottom: rect.bottom,
        right: rect.right,
      },
      viewport: { width: window.innerWidth, height: window.innerHeight },
      topTag: top?.tagName,
      topClass: top?.getAttribute("class"),
      contains: top !== null && node.contains(top),
    };
  }, element);
  if (!diagnostics.reachable) {
    throw new Error(
      `Cible non cliquable ou recouverte : ${selector} ${JSON.stringify(diagnostics)}`,
    );
  }
  await browser.execute((node: HTMLElement) => node.click(), element);
}

export async function replaceValue(
  browser: Browser,
  selector: string,
  value: string,
): Promise<void> {
  const element = await waitForDisplayed(browser, selector);
  await element.clearValue();
  await element.setValue(value);
}

// Les erreurs de saisie sont volontairement génériques : un driver peut inclure
// la valeur dans son exception. Le mot de passe ne doit jamais finir dans un
// rapport Vitest ou un log CI.
export async function replaceSecret(
  browser: Browser,
  selector: string,
  value: string,
): Promise<void> {
  try {
    await replaceValue(browser, selector, value);
  } catch {
    throw new Error(
      `Échec de la saisie secrète dans ${selector} (valeur volontairement masquée).`,
    );
  }
}

export async function unlock(browser: Browser, password: string): Promise<void> {
  await waitForDisplayed(browser, selectors.password);
  await replaceSecret(browser, selectors.password, password);
  await click(browser, selectors.lockSubmit);
  await waitForDisplayed(browser, selectors.app, 30_000);
  await waitForAbsent(browser, selectors.password, 30_000);
}

export async function closeDetail(browser: Browser): Promise<void> {
  if ((await browser.$$(selectors.detailScrim)).length === 0) return;
  await click(browser, selectors.backToList);
  await waitForAbsent(browser, selectors.detailScrim);
}

export async function lock(browser: Browser): Promise<void> {
  // Sur écran étroit, le détail et son scrim recouvrent la navigation : on
  // retourne d'abord à la liste, comme le ferait un utilisateur.
  await closeDetail(browser);
  // Les scénarios appellent cette fonction uniquement sans éditeur ouvert et
  // avec un coffre propre : lockWithGuard ne doit donc afficher aucun confirm.
  await click(browser, selectors.lockVault);
  await waitForDisplayed(browser, selectors.password, 30_000);
  await waitForAbsent(browser, selectors.app, 30_000);
}

export async function clickEntry(
  browser: Browser,
  title: string,
): Promise<void> {
  const entries = await browser.$$(selectors.entryItem);
  for (const entry of entries) {
    const name = await entry.$(selectors.entryName);
    if ((await textOf(browser, name)) === title) {
      await entry.click();
      return;
    }
  }
  throw new Error(`Entrée de fixture introuvable : ${title}`);
}

export async function saveVault(browser: Browser): Promise<void> {
  await browser.keys([Key.Ctrl, "s"]);
  await browser.keys(Key.NULL);
  await waitForText(browser, selectors.vaultMeta, "local · .kdbx", 30_000);
}

/**
 * Retourne seulement un booléen. Le HTML et les valeurs de champs restent dans
 * la WebView ; ni les marqueurs ni une éventuelle valeur secrète ne sont
 * retournés à Vitest, donc ils ne peuvent pas apparaître dans un diff d'échec.
 */
export async function domContainsAnySecret(
  browser: Browser,
  markers: readonly string[],
): Promise<boolean> {
  try {
    return await browser.execute((secrets: string[]) => {
      const html = document.documentElement?.outerHTML ?? "";
      const values = Array.from(
        document.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>(
          "input, textarea",
        ),
        (field) => field.value,
      );
      return secrets.some(
        (secret) =>
          html.includes(secret) ||
          values.some((value) => value.includes(secret)),
      );
    }, [...markers]);
  } catch {
    throw new Error(
      "Échec du contrôle booléen des secrets dans le DOM (contenu masqué).",
    );
  }
}
