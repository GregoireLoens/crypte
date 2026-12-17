import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import SettingsDialog from "./SettingsDialog.svelte";
import type { AuditReport, Settings, VaultStatus } from "$lib/types";

const api = vi.hoisted(() => ({
  settingsUpdate: vi.fn(),
  vaultAudit: vi.fn(),
  vaultRekey: vi.fn(),
  vaultRestoreBackup: vi.fn(),
  vaultExport: vi.fn(),
  vaultImport: vi.fn(),
  keyfileCheck: vi.fn(),
  keyfileGenerate: vi.fn(),
}));

const dialog = vi.hoisted(() => ({
  open: vi.fn(),
  save: vi.fn(),
}));

vi.mock("$lib/api", () => api);
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: dialog.open,
  save: dialog.save,
}));

const defaults: Settings = {
  clipboard_clear_seconds: 20,
  auto_lock_minutes: 5,
  clear_clipboard_on_lock: true,
};

const status: VaultStatus = {
  path: "/tmp/coffre.kdbx",
  dirty: false,
  keyfile: null,
  backup_available: true,
};

const emptyReport: AuditReport = {
  total_entries: 0,
  weak: [],
  reused: [],
  old: [],
  without_totp: 0,
};

function renderDialog(overrides: Partial<Settings> = {}) {
  const onsettingsupdated = vi.fn();
  const onvaultchanged = vi.fn().mockResolvedValue(undefined);
  const onselectentry = vi.fn();
  const onclose = vi.fn();
  const utils = render(SettingsDialog, {
    props: {
      settings: { ...defaults, ...overrides },
      vaultStatus: status,
      onclose,
      onsettingsupdated,
      onvaultchanged,
      onselectentry,
    },
  });
  return { ...utils, onsettingsupdated, onvaultchanged, onselectentry, onclose };
}

describe("SettingsDialog", () => {
  beforeEach(() => {
    for (const fn of Object.values(api)) fn.mockReset();
    dialog.open.mockReset();
    dialog.save.mockReset();
    api.vaultAudit.mockResolvedValue(emptyReport);
    api.settingsUpdate.mockImplementation(async (settings) => settings);
    api.vaultRekey.mockResolvedValue(status);
    api.vaultRestoreBackup.mockResolvedValue(status);
    api.vaultExport.mockResolvedValue(3);
    api.vaultImport.mockResolvedValue({
      imported: 2,
      skipped: 1,
      errors: [],
    });
    dialog.save.mockResolvedValue("/tmp/export.json");
    dialog.open.mockResolvedValue("/tmp/import.csv");
    vi.spyOn(window, "confirm").mockReturnValue(true);
  });

  it("enregistre les réglages généraux validés", async () => {
    const { onsettingsupdated } = renderDialog();
    await waitFor(() => expect(api.vaultAudit).toHaveBeenCalled());

    await fireEvent.change(screen.getByLabelText(/Effacement du presse-papiers/i), {
      target: { value: "60" },
    });
    await fireEvent.change(screen.getByLabelText(/Verrouillage automatique/i), {
      target: { value: "15" },
    });
    await fireEvent.click(
      screen.getByLabelText(/Effacer le presse-papiers au verrouillage/i),
    );
    await fireEvent.click(
      screen.getByRole("button", { name: /Enregistrer les réglages/i }),
    );

    await waitFor(() => {
      expect(api.settingsUpdate).toHaveBeenCalledWith({
        clipboard_clear_seconds: 60,
        auto_lock_minutes: 15,
        clear_clipboard_on_lock: false,
      });
    });
    expect(onsettingsupdated).toHaveBeenCalledWith({
      clipboard_clear_seconds: 60,
      auto_lock_minutes: 15,
      clear_clipboard_on_lock: false,
    });
    expect(screen.getByRole("status")).toHaveTextContent(
      /Réglages enregistrés/i,
    );
  });

  it("change les facteurs de protection et restaure le backup", async () => {
    const { onvaultchanged } = renderDialog();
    await fireEvent.click(
      screen.getByRole("tab", { name: /Sécurité/i }),
    );

    await fireEvent.input(screen.getByLabelText(/Nouveau mot de passe maître/i), {
      target: { value: "nouveau-pw" },
    });
    await fireEvent.input(screen.getByLabelText(/Confirmer le mot de passe/i), {
      target: { value: "nouveau-pw" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: /Appliquer le nouveau facteur/i }),
    );

    await waitFor(() => {
      expect(api.vaultRekey).toHaveBeenCalledWith("nouveau-pw", null);
    });
    expect(onvaultchanged).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("status")).toHaveTextContent(
      /Facteurs de protection mis à jour/i,
    );

    await fireEvent.click(
      screen.getByRole("button", { name: /Restaurer la sauvegarde/i }),
    );
    await waitFor(() => expect(api.vaultRestoreBackup).toHaveBeenCalled());
    expect(onvaultchanged).toHaveBeenCalledTimes(2);
    expect(screen.getByRole("status")).toHaveTextContent(
      /Sauvegarde restaurée/i,
    );
  });

  it("refuse des mots de passe différents", async () => {
    renderDialog();
    await fireEvent.click(
      screen.getByRole("tab", { name: /Sécurité/i }),
    );
    await fireEvent.input(screen.getByLabelText(/Nouveau mot de passe maître/i), {
      target: { value: "a" },
    });
    await fireEvent.input(screen.getByLabelText(/Confirmer le mot de passe/i), {
      target: { value: "b" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: /Appliquer le nouveau facteur/i }),
    );
    expect(api.vaultRekey).not.toHaveBeenCalled();
    expect(screen.getByRole("alert")).toHaveTextContent(
      /ne correspondent pas/i,
    );
  });

  it("exporte et importe avec rapport", async () => {
    const { onvaultchanged } = renderDialog();
    await fireEvent.click(
      screen.getByRole("tab", { name: /Import \/ Export/i }),
    );

    await fireEvent.click(
      screen.getByRole("button", { name: /Exporter en JSON/i }),
    );
    await waitFor(() => {
      expect(api.vaultExport).toHaveBeenCalledWith(
        "/tmp/export.json",
        "json",
      );
      expect(screen.getByRole("status")).toHaveTextContent(/3 entrée/);
    });

    await fireEvent.click(
      screen.getByRole("button", { name: /Importer un CSV/i }),
    );
    await waitFor(() => {
      expect(api.vaultImport).toHaveBeenCalledWith("/tmp/import.csv", "csv");
      expect(onvaultchanged).toHaveBeenCalledTimes(1);
      expect(screen.getByRole("status")).toHaveTextContent(
        /2 entrée.*1 doublon/,
      );
    });
  });

  it("affiche l'audit local et permet d'ouvrir une entrée signalée", async () => {
    api.vaultAudit.mockResolvedValue({
      total_entries: 3,
      weak: [
        {
          uuid: "u-faible",
          title: "Faible",
          username: "alice",
          group: "Internet",
          score: 1,
          length: 8,
        },
      ],
      reused: [
        {
          count: 2,
          entries: [
            {
              uuid: "u-r1",
              title: "Réutilisé 1",
              username: null,
              group: "Banque",
              score: 4,
              length: 24,
            },
            {
              uuid: "u-r2",
              title: "Réutilisé 2",
              username: null,
              group: "Banque",
              score: 4,
              length: 24,
            },
          ],
        },
      ],
      old: [],
      without_totp: 2,
    });
    const { onselectentry, onclose } = renderDialog();
    await fireEvent.click(screen.getByRole("tab", { name: /Audit/i }));
    await waitFor(() => {
      expect(screen.getByText(/Mots de passe faibles \(1\)/)).toBeInTheDocument();
    });
    expect(screen.getByText(/Mots de passe réutilisés \(1 groupe\)/)).toBeInTheDocument();
    expect(screen.getByText(/Have I Been Pwned/i)).toBeInTheDocument();

    const weakRow = screen.getByRole("button", { name: /Faible/ });
    await fireEvent.click(weakRow);
    expect(onselectentry).toHaveBeenCalledWith("u-faible");
    expect(onclose).toHaveBeenCalled();
  });
});
