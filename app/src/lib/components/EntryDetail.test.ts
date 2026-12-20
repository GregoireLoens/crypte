import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import EntryDetail from "./EntryDetail.svelte";
import type {
  EntryDetails,
  PasswordStrength,
  TotpStatus,
} from "#lib/types.ts";

const { copyWithAutoClear } = vi.hoisted(() => ({
  copyWithAutoClear: vi.fn(),
}));

vi.mock("#lib/clipboard.ts", () => ({ copyWithAutoClear }));
vi.mock("#lib/api.ts", () => ({
  entryTotp: vi.fn(),
  passwordStrength: vi.fn(),
}));

import { entryTotp, passwordStrength } from "#lib/api.ts";

const details: EntryDetails = {
  info: {
    uuid: "11111111-1111-4111-8111-111111111111",
    title: "GitHub",
    username: "alice",
    url: "https://github.com",
    group: "Internet",
    tags: ["dev", "pro"],
    favorite: false,
    has_totp: true,
  },
  password: "s3cr3t!",
  notes: "Une note",
  custom_fields: [
    { name: "Compte", value: "perso", protected: false },
    { name: "PIN", value: "1234", protected: true },
  ],
  otp: "otpauth://totp/Crypte:alice?secret=GEZDGNBVGY3TQOJQ&period=30&digits=8",
  attachments: [{ name: "piece.txt", size: 2048, protected: true }],
  history: [
    {
      index: 0,
      title: "GitHub ancien",
      username: "alice",
      url: null,
      notes: null,
      tags: ["dev"],
      favorite: false,
    },
  ],
};

const totpStatus: TotpStatus = {
  code: "12345678",
  valid_for: 12,
  period: 30,
  digits: 8,
  issuer: "Crypte",
  label: "Crypte:alice",
};

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function renderDetail(
  entry: EntryDetails = details,
  review: { title: string; text: string } | null = null,
) {
  const callbacks = {
    onedit: vi.fn(),
    ondelete: vi.fn(),
    onback: vi.fn(),
    onfavorite: vi.fn(),
    onduplicate: vi.fn(),
    ongenerate: vi.fn(),
    onrestorehistory: vi.fn(),
    onattachmentadd: vi.fn(),
    onattachmentexport: vi.fn(),
    onattachmentremove: vi.fn(),
  };
  const view = render(EntryDetail, {
    props: {
      details: entry,
      review,
      ...callbacks,
    },
  });
  return { ...view, callbacks };
}

describe("EntryDetail", () => {
  beforeEach(() => {
    vi.useRealTimers();
    copyWithAutoClear.mockReset().mockResolvedValue(undefined);
    vi.mocked(entryTotp).mockReset().mockResolvedValue(totpStatus);
    vi.mocked(passwordStrength).mockReset().mockResolvedValue({
      score: 2,
      bits: 45,
    });
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("affiche tags, favoris, champs personnalisés protégés et TOTP", async () => {
    const { container } = renderDetail();

    expect(screen.getByText("#dev")).toBeInTheDocument();
    expect(screen.getByText("#pro")).toBeInTheDocument();
    expect(screen.getByText("Compte")).toBeInTheDocument();
    expect(screen.getByText("perso")).toBeInTheDocument();
    // Valeur protégée masquée tant qu'on ne la révèle pas.
    expect(screen.queryByText("1234")).not.toBeInTheDocument();
    await fireEvent.click(
      screen.getByRole("button", { name: "Afficher la valeur" }),
    );
    expect(screen.getByText("1234")).toBeInTheDocument();

    await waitFor(() => {
      expect(
        container.querySelector(".totp-code")?.textContent?.replace(/\s/g, ""),
      ).toBe("12345678");
    });
    expect(screen.getByText("Crypte:alice")).toBeInTheDocument();
    expect(entryTotp).toHaveBeenCalledWith(details.info.uuid);

    await fireEvent.click(
      screen.getByRole("button", { name: "Copier le code TOTP" }),
    );
    expect(copyWithAutoClear).toHaveBeenCalledWith("12345678");
  });

  it("utilise le score du cœur pour a.repeat(20)", async () => {
    const password = "a".repeat(20);
    vi.mocked(passwordStrength).mockResolvedValue({
      score: 1,
      bits: 37.603_517_745_128_734,
    });
    const { container } = renderDetail({ ...details, password, otp: null });

    await waitFor(() => expect(passwordStrength).toHaveBeenCalledWith(password));
    expect(await screen.findByText("Faible")).toBeInTheDocument();
    expect(screen.getByText("20 caractères")).toBeInTheDocument();
    expect(container.querySelectorAll(".strength__bars .is-on")).toHaveLength(1);
  });

  it("compte les caractères Unicode comme le cœur", async () => {
    const password = "🔐".repeat(20);
    const { container } = renderDetail({ ...details, password, otp: null });

    await waitFor(() => expect(passwordStrength).toHaveBeenCalledWith(password));
    expect(await screen.findByText("Moyen")).toBeInTheDocument();
    expect(screen.getByText("20 caractères")).toBeInTheDocument();
    expect(container.querySelector(".strength__meta")).not.toHaveTextContent(
      "40 caractères",
    );
  });

  it("garde TOTP, date et pièces jointes visibles avec un mot de passe null", async () => {
    const entry: EntryDetails = {
      ...details,
      password: null,
      info: { ...details.info, last_modified: 1_765_900_000 },
    };
    const { container } = renderDetail(entry);

    await waitFor(() =>
      expect(container.querySelector(".totp-code")).not.toBeNull(),
    );
    expect(passwordStrength).not.toHaveBeenCalled();
    expect(container.querySelector(".strength")).toBeNull();
    expect(container.querySelector(".meta-grid")).toHaveTextContent("TOTP");
    expect(container.querySelector(".meta-grid")).toHaveTextContent("Activé");
    expect(container.querySelector(".meta-grid")).toHaveTextContent(
      "Dernière modification",
    );
    expect(container.querySelector(".meta-grid")).toHaveTextContent(
      "Pièces jointes",
    );
    expect(screen.getByText("piece.txt")).toBeInTheDocument();
  });

  it("garde les métadonnées visibles quand le calcul de robustesse échoue", async () => {
    vi.mocked(passwordStrength).mockRejectedValueOnce(
      new Error("Analyse indisponible"),
    );
    const { container } = renderDetail();

    expect(await screen.findByText("Analyse indisponible")).toBeInTheDocument();
    await waitFor(() =>
      expect(container.querySelector(".totp-code")).not.toBeNull(),
    );
    expect(container.querySelector(".strength")).toBeNull();
    expect(container.querySelector(".meta-grid")).toHaveTextContent("Activé");
    expect(container.querySelector(".meta-grid")).toHaveTextContent(
      "Dernière modification",
    );
    expect(container.querySelector(".meta-grid")).toHaveTextContent(
      "Pièces jointes",
    );
    expect(screen.getByText("piece.txt")).toBeInTheDocument();
  });

  it("ignore une robustesse tardive après changement de mot de passe", async () => {
    const first = deferred<PasswordStrength>();
    const second = deferred<PasswordStrength>();
    vi.mocked(passwordStrength)
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const initial: EntryDetails = {
      ...details,
      password: "premier",
      otp: null,
    };
    const view = renderDetail(initial);
    await waitFor(() =>
      expect(passwordStrength).toHaveBeenNthCalledWith(1, "premier"),
    );

    await view.rerender({
      details: { ...initial, password: "second" },
    });
    await waitFor(() =>
      expect(passwordStrength).toHaveBeenNthCalledWith(2, "second"),
    );
    second.resolve({ score: 4, bits: 110 });
    expect(await screen.findByText("Fort")).toBeInTheDocument();

    first.resolve({ score: 1, bits: 10 });
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(screen.getByText("Fort")).toBeInTheDocument();
    expect(screen.queryByText("Faible")).not.toBeInTheDocument();
    expect(view.container.querySelectorAll(".strength__bars .is-on")).toHaveLength(4);
  });

  it("déclenche les actions favori, historique et pièces jointes", async () => {
    const { callbacks } = renderDetail();
    const {
      onfavorite,
      onrestorehistory,
      onattachmentadd,
      onattachmentexport,
      onattachmentremove,
    } = callbacks;

    await fireEvent.click(
      screen.getByRole("button", { name: "Ajouter aux favoris" }),
    );
    expect(onfavorite).toHaveBeenCalledTimes(1);

    await fireEvent.click(screen.getByRole("button", { name: /Restaurer/i }));
    expect(onrestorehistory).toHaveBeenCalledWith(0);

    await fireEvent.click(screen.getByRole("button", { name: /^Ajouter$/i }));
    expect(onattachmentadd).toHaveBeenCalledTimes(1);

    await fireEvent.click(
      screen.getByRole("button", { name: "Exporter la pièce jointe" }),
    );
    expect(onattachmentexport).toHaveBeenCalledWith("piece.txt");

    await fireEvent.click(
      screen.getByRole("button", { name: "Supprimer la pièce jointe" }),
    );
    expect(onattachmentremove).toHaveBeenCalledWith("piece.txt");
  });

  it("révèle le mot de passe et copie les valeurs avec le message adapté", async () => {
    renderDetail();
    const credentials = screen.getByRole("region", { name: "Identifiants" });

    expect(screen.queryByText("s3cr3t!")).not.toBeInTheDocument();
    await fireEvent.click(
      within(credentials).getByRole("button", {
        name: "Afficher le mot de passe",
      }),
    );
    expect(screen.getByText("s3cr3t!")).toBeInTheDocument();
    await fireEvent.click(
      within(credentials).getByRole("button", {
        name: "Masquer le mot de passe",
      }),
    );
    expect(screen.queryByText("s3cr3t!")).not.toBeInTheDocument();

    await fireEvent.click(
      within(credentials).getByRole("button", {
        name: "Copier le mot de passe",
      }),
    );
    expect(copyWithAutoClear).toHaveBeenCalledWith("s3cr3t!");
    await waitFor(() => {
      expect(screen.getByRole("status")).toHaveTextContent(
        "Mot de passe copié dans le presse-papiers.",
      );
    });

    await fireEvent.click(
      within(credentials).getByRole("button", {
        name: "Copier l’identifiant",
      }),
    );
    expect(copyWithAutoClear).toHaveBeenCalledWith("alice");
    await waitFor(() => {
      expect(screen.getByRole("status")).toHaveTextContent(
        "Identifiant copié dans le presse-papiers.",
      );
    });

    await fireEvent.click(
      within(credentials).getByRole("button", { name: "Copier l’URL" }),
    );
    expect(copyWithAutoClear).toHaveBeenCalledWith("https://github.com");
    await waitFor(() => {
      expect(screen.getByRole("status")).toHaveTextContent(
        "URL copiée dans le presse-papiers.",
      );
    });

    await fireEvent.click(
      screen.getAllByRole("button", { name: "Copier la valeur du champ" })[0],
    );
    expect(copyWithAutoClear).toHaveBeenCalledWith("perso");
    await waitFor(() => {
      expect(screen.getByRole("status")).toHaveTextContent(
        "Valeur du champ copiée dans le presse-papiers.",
      );
    });
  });

  it("déclenche les callbacks d’en-tête, de revue et du menu", async () => {
    const { callbacks } = renderDetail(details, {
      title: "Mot de passe à renouveler",
      text: "Cette entrée doit être revue.",
    });

    await fireEvent.click(
      screen.getByRole("button", { name: "Retour à la liste" }),
    );
    expect(callbacks.onback).toHaveBeenCalledTimes(1);

    await fireEvent.click(
      screen.getAllByRole("button", { name: "Modifier l’entrée" })[0],
    );
    expect(callbacks.onedit).toHaveBeenCalledTimes(1);

    await fireEvent.click(screen.getByRole("button", { name: "Générer" }));
    expect(callbacks.ongenerate).toHaveBeenCalledTimes(1);

    await fireEvent.click(
      screen.getByRole("button", { name: "Plus d’options" }),
    );
    await fireEvent.click(
      within(screen.getByRole("menu")).getByRole("menuitem", {
        name: "Modifier",
      }),
    );
    expect(callbacks.onedit).toHaveBeenCalledTimes(2);
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();

    await fireEvent.click(
      screen.getByRole("button", { name: "Plus d’options" }),
    );
    await fireEvent.click(
      within(screen.getByRole("menu")).getByRole("menuitem", {
        name: "Dupliquer",
      }),
    );
    expect(callbacks.onduplicate).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();

    await fireEvent.click(
      screen.getByRole("button", { name: "Plus d’options" }),
    );
    await fireEvent.click(
      within(screen.getByRole("menu")).getByRole("menuitem", {
        name: "Supprimer",
      }),
    );
    expect(callbacks.ondelete).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();

    await fireEvent.click(
      screen.getByRole("button", { name: "Plus d’options" }),
    );
    expect(screen.getByRole("menu")).toBeInTheDocument();
    await fireEvent.click(document.body);
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });

  it("navigue dans le menu au clavier et restitue le focus", async () => {
    renderDetail();
    const toggle = screen.getByRole("button", { name: "Plus d’options" });
    await fireEvent.click(toggle);
    const menu = screen.getByRole("menu", { name: "Actions de l’entrée" });
    const items = within(menu).getAllByRole("menuitem");
    await waitFor(() => expect(items[0]).toHaveFocus());

    await fireEvent.keyDown(menu, { key: "ArrowDown" });
    expect(items[1]).toHaveFocus();
    await fireEvent.keyDown(menu, { key: "ArrowDown" });
    expect(items[2]).toHaveFocus();
    await fireEvent.keyDown(menu, { key: "ArrowDown" });
    expect(items[0]).toHaveFocus();
    await fireEvent.keyDown(menu, { key: "ArrowUp" });
    expect(items[2]).toHaveFocus();
    await fireEvent.keyDown(menu, { key: "Home" });
    expect(items[0]).toHaveFocus();
    await fireEvent.keyDown(menu, { key: "End" });
    expect(items[2]).toHaveFocus();

    await fireEvent.keyDown(menu, { key: "Escape" });
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(toggle).toHaveFocus();
  });

  it("affiche l’erreur TOTP normalisée", async () => {
    vi.mocked(entryTotp).mockRejectedValueOnce(new Error("Service indisponible"));
    renderDetail();

    await waitFor(() => {
      expect(screen.getByText("Service indisponible")).toBeInTheDocument();
    });
    expect(screen.queryByText("Calcul du code…")).not.toBeInTheDocument();
  });

  it("rafraîchit le TOTP chaque seconde et arrête le polling au démontage", async () => {
    vi.useFakeTimers();
    const view = renderDetail();
    await vi.advanceTimersByTimeAsync(0);
    expect(entryTotp).toHaveBeenCalledTimes(1);

    await vi.advanceTimersByTimeAsync(1000);
    expect(entryTotp).toHaveBeenCalledTimes(2);

    view.unmount();
    await vi.advanceTimersByTimeAsync(3000);
    expect(entryTotp).toHaveBeenCalledTimes(2);
  });

  it("efface le message de copie après quatre secondes", async () => {
    vi.useFakeTimers();
    renderDetail({ ...details, otp: null });
    const credentials = screen.getByRole("region", { name: "Identifiants" });

    await fireEvent.click(
      within(credentials).getByRole("button", {
        name: "Copier l’identifiant",
      }),
    );
    await vi.advanceTimersByTimeAsync(0);
    expect(screen.getByRole("status")).toHaveTextContent(
      "Identifiant copié dans le presse-papiers.",
    );

    await vi.advanceTimersByTimeAsync(3999);
    expect(screen.getByRole("status")).toBeInTheDocument();
    await vi.advanceTimersByTimeAsync(1);
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("nettoie le minuteur de copie au démontage", async () => {
    vi.useFakeTimers();
    const setTimeoutSpy = vi.spyOn(globalThis, "setTimeout");
    const view = renderDetail({ ...details, otp: null });
    const credentials = screen.getByRole("region", { name: "Identifiants" });

    await fireEvent.click(
      within(credentials).getByRole("button", {
        name: "Copier l’identifiant",
      }),
    );
    await vi.advanceTimersByTimeAsync(0);
    const timerIndex = setTimeoutSpy.mock.calls.findIndex(
      (call) => call[1] === 4000,
    );
    expect(timerIndex).toBeGreaterThanOrEqual(0);
    const copyTimer = setTimeoutSpy.mock.results[timerIndex].value;
    const clearTimeoutSpy = vi.spyOn(globalThis, "clearTimeout");

    view.unmount();
    expect(clearTimeoutSpy).toHaveBeenCalledWith(copyTimer);
  });
});
