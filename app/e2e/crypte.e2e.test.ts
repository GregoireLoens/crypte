import { readFile } from "node:fs/promises";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { e2eConfig, fixture, fixtureSecrets } from "./config.ts";
import { startE2ESession, type E2ESession } from "./harness.ts";
import {
  click,
  clickEntry,
  closeDetail,
  domContainsAnySecret,
  lock,
  replaceSecret,
  replaceValue,
  saveVault,
  selectors,
  unlock,
  waitForAbsent,
  waitForDisplayed,
  waitForText,
} from "./ui.ts";

let session: E2ESession | undefined;

beforeEach(async () => {
  session = await startE2ESession();
  try {
    const { browser } = session;
    // Le last-vault.txt prérempli doit sélectionner directement ce KDBX.
    await waitForDisplayed(browser, selectors.password, 30_000);
    await waitForText(browser, selectors.vaultName, fixture.vaultName, 30_000);
  } catch (error) {
    await session.close().catch(() => undefined);
    session = undefined;
    throw error;
  }
});

afterEach(async () => {
  const current = session;
  session = undefined;
  if (current) await current.close();
});

describe("Crypte native — vrai binaire Tauri et vrai KDBX", () => {
  it("refuse un mauvais mot de passe, puis ouvre les entrées et leur détail", async () => {
    const { browser } = session!;

    await replaceSecret(browser, selectors.password, e2eConfig.wrongPassword);
    await click(browser, selectors.lockSubmit);
    await waitForText(
      browser,
      selectors.lockAlert,
      "mot de passe ou fichier clé incorrect",
      30_000,
    );
    // Le champ est purgé après l'échec et aucune entrée n'a fuité dans le DOM.
    expect(await domContainsAnySecret(browser, fixtureSecrets)).toBe(false);
    expect(await browser.$$(selectors.entryItem)).toHaveLength(0);

    await unlock(browser, e2eConfig.masterPassword);
    await waitForText(browser, selectors.listCount, "2 entrées", 30_000);
    expect(await browser.$$(selectors.entryItem)).toHaveLength(2);

    await clickEntry(browser, fixture.secondTitle);
    await waitForText(browser, selectors.detailTitle, fixture.secondTitle);
    await waitForText(browser, selectors.detailPane, fixture.secondUsername);
    await waitForText(browser, selectors.detailPane, fixture.secondNotes);
  });

  it("verrouille sans secrets dans le DOM puis rouvre le même coffre", async () => {
    const { browser } = session!;
    await unlock(browser, e2eConfig.masterPassword);
    await waitForText(browser, selectors.listCount, "2 entrées", 30_000);
    await clickEntry(browser, fixture.firstTitle);
    await waitForText(browser, selectors.detailTitle, fixture.firstTitle);

    // Révéler le secret rend le contrôle non trivial : il est bien dans le DOM
    // avant le verrouillage, puis devra en disparaître avec toute la vue détail.
    await click(browser, selectors.revealPassword);
    await waitForDisplayed(browser, selectors.hidePassword);
    expect(
      await domContainsAnySecret(browser, [e2eConfig.entryPassword]),
    ).toBe(true);

    await lock(browser);
    expect(await domContainsAnySecret(browser, fixtureSecrets)).toBe(false);
    expect(await browser.$$(selectors.entryItem)).toHaveLength(0);
    expect(await browser.$$(selectors.detailPane)).toHaveLength(0);

    await unlock(browser, e2eConfig.masterPassword);
    await waitForText(browser, selectors.listCount, "2 entrées", 30_000);
    await clickEntry(browser, fixture.firstTitle);
    await waitForText(browser, selectors.detailTitle, fixture.firstTitle);
    await click(browser, selectors.revealPassword);
    await waitForDisplayed(browser, selectors.hidePassword);
    expect(
      await domContainsAnySecret(browser, [e2eConfig.entryPassword]),
    ).toBe(true);
  });

  it("crée, édite, sauvegarde et recherche une entrée persistante", async () => {
    const { browser, vaultPath } = session!;
    const createdTitle = "Création E2E";
    const editedTitle = "Édition E2E";
    const createdUsername = "e2e-user-created";
    const editedUsername = "e2e-user-edited";
    const createdPassword = "fixture-created-password-not-real";
    const editedPassword = "fixture-edited-password-not-real";

    await unlock(browser, e2eConfig.masterPassword);
    await waitForText(browser, selectors.listCount, "2 entrées", 30_000);

    await click(browser, selectors.newEntry);
    await waitForDisplayed(browser, selectors.editor);
    await replaceValue(browser, "#f-title", createdTitle);
    await replaceValue(browser, "#f-group", "E2E");
    await replaceValue(browser, "#f-user", createdUsername);
    await replaceSecret(browser, "#f-pw", createdPassword);
    await replaceValue(browser, "#f-url", "https://created.e2e.invalid");
    await replaceValue(browser, "#f-notes", "Note créée par le test E2E");
    await click(browser, selectors.editorSubmit);
    await waitForAbsent(browser, selectors.editor, 30_000);
    await waitForText(browser, selectors.detailTitle, createdTitle, 30_000);
    await waitForText(browser, selectors.vaultMeta, "modifié", 30_000);

    await click(browser, selectors.editEntry);
    await waitForDisplayed(browser, selectors.editor);
    await waitForText(browser, "#entry-editor-title", "Modifier l’entrée");
    await replaceValue(browser, "#f-title", editedTitle);
    await replaceValue(browser, "#f-user", editedUsername);
    await replaceSecret(browser, "#f-pw", editedPassword);
    await replaceValue(browser, "#f-notes", "Note éditée par le test E2E");
    await click(browser, selectors.editorSubmit);
    await waitForAbsent(browser, selectors.editor, 30_000);
    await waitForText(browser, selectors.detailTitle, editedTitle, 30_000);

    // Le CRUD est encore en mémoire. Ctrl+S doit appeler vault_save et réécrire
    // atomiquement le vrai KDBX ; la comparaison porte sur des octets chiffrés.
    const beforeSave = await readFile(vaultPath);
    await saveVault(browser);
    const afterSave = await readFile(vaultPath);
    expect(beforeSave.equals(afterSave)).toBe(false);

    await closeDetail(browser);
    await replaceValue(browser, selectors.search, editedUsername);
    await waitForText(browser, selectors.listCount, "1 résultat", 30_000);
    expect(await browser.$$(selectors.entryItem)).toHaveLength(1);
    await waitForText(browser, selectors.entryName, editedTitle);
    await click(browser, selectors.clearSearch);
    await waitForText(browser, selectors.listCount, "3 entrées", 30_000);

    // Verrouillage sans confirm (coffre propre), puis preuve que la sauvegarde,
    // pas seulement l'état Svelte courant, a conservé la création et l'édition.
    await lock(browser);
    expect(
      await domContainsAnySecret(browser, [
        e2eConfig.masterPassword,
        createdPassword,
        editedPassword,
      ]),
    ).toBe(false);

    await unlock(browser, e2eConfig.masterPassword);
    await closeDetail(browser);
    await replaceValue(browser, selectors.search, editedUsername);
    await waitForText(browser, selectors.listCount, "1 résultat", 30_000);
    await clickEntry(browser, editedTitle);
    await waitForText(browser, selectors.detailTitle, editedTitle);
    await waitForText(browser, selectors.detailPane, editedUsername);
    await waitForText(browser, selectors.detailPane, "Note éditée par le test E2E");
    await click(browser, selectors.revealPassword);
    await waitForDisplayed(browser, selectors.hidePassword);
    expect(await domContainsAnySecret(browser, [editedPassword])).toBe(true);
    expect(await domContainsAnySecret(browser, [createdPassword])).toBe(false);
  });
});
