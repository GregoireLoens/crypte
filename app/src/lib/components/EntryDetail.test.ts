import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import EntryDetail from "./EntryDetail.svelte";
import type { EntryDetails } from "#lib/types.ts";

const { copyWithAutoClear } = vi.hoisted(() => ({
  copyWithAutoClear: vi.fn(),
}));

vi.mock("#lib/clipboard.ts", () => ({ copyWithAutoClear }));
vi.mock("#lib/api.ts", () => ({
  entryTotp: vi.fn(),
}));

import { entryTotp } from "#lib/api.ts";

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

describe("EntryDetail", () => {
  beforeEach(() => {
    copyWithAutoClear.mockReset().mockResolvedValue(undefined);
    vi.mocked(entryTotp).mockReset().mockResolvedValue({
      code: "12345678",
      valid_for: 12,
      period: 30,
      digits: 8,
      issuer: "Crypte",
      label: "Crypte:alice",
    });
  });

  it("affiche tags, favoris, champs personnalisés protégés et TOTP", async () => {
    const { container } = render(EntryDetail, {
      props: {
        details,
        onedit: vi.fn(),
        ondelete: vi.fn(),
        onfavorite: vi.fn(),
        onrestorehistory: vi.fn(),
        onattachmentadd: vi.fn(),
        onattachmentexport: vi.fn(),
        onattachmentremove: vi.fn(),
      },
    });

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

  it("déclenche les actions favori, historique et pièces jointes", async () => {
    const onfavorite = vi.fn();
    const onrestorehistory = vi.fn();
    const onattachmentadd = vi.fn();
    const onattachmentexport = vi.fn();
    const onattachmentremove = vi.fn();
    render(EntryDetail, {
      props: {
        details,
        onedit: vi.fn(),
        ondelete: vi.fn(),
        onfavorite,
        onrestorehistory,
        onattachmentadd,
        onattachmentexport,
        onattachmentremove,
      },
    });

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
});
