import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import SettingsView from "./SettingsView.svelte";
import type {
  AuditReport,
  AuditState,
  BackupInfo,
  Settings,
  VaultStatus,
} from "#lib/types.ts";

const api = vi.hoisted(() => ({
  settingsUpdate: vi.fn(),
  vaultRekey: vi.fn(),
  vaultRestoreBackup: vi.fn(),
  vaultBackupList: vi.fn(),
  vaultBackupCreate: vi.fn(),
  vaultBackupRestore: vi.fn(),
  vaultBackupDelete: vi.fn(),
  vaultExport: vi.fn(),
  vaultImport: vi.fn(),
  keyfileCheck: vi.fn(),
  keyfileGenerate: vi.fn(),
}));

const dialog = vi.hoisted(() => ({
  open: vi.fn(),
  save: vi.fn(),
}));

vi.mock("#lib/api.ts", () => api);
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

function renderView(
  overrides: Partial<Settings> = {},
  auditState: AuditState = { status: "ready", report: emptyReport },
  onvaultchangedImpl: () => Promise<void> | void = () => Promise.resolve(),
) {
  const onsettingsupdated = vi.fn();
  const onvaultchanged = vi.fn(onvaultchangedImpl);
  const onlocknow = vi.fn();
  const onviewreview = vi.fn();
  const onauditretry = vi.fn();
  const utils = render(SettingsView, {
    props: {
      settings: { ...defaults, ...overrides },
      vaultStatus: status,
      auditState,
      onsettingsupdated,
      onvaultchanged,
      onlocknow,
      onviewreview,
      onauditretry,
    },
  });
  return {
    ...utils,
    onsettingsupdated,
    onvaultchanged,
    onlocknow,
    onviewreview,
    onauditretry,
  };
}

function deferred<T>() {
  let resolve!: (value: T | PromiseLike<T>) => void;
  const promise = new Promise<T>((res) => {
    resolve = res;
  });
  return { promise, resolve };
}

describe("SettingsView", () => {
  beforeEach(() => {
    for (const fn of Object.values(api)) fn.mockReset();
    dialog.open.mockReset();
    dialog.save.mockReset();
    api.settingsUpdate.mockImplementation(async (settings) => settings);
    api.vaultRekey.mockResolvedValue(status);
    api.vaultRestoreBackup.mockResolvedValue(status);
    api.vaultBackupList.mockResolvedValue([]);
    api.vaultBackupCreate.mockResolvedValue({
      name: "coffre.kdbx.2026-12-17-153000.bak",
      size_bytes: 2048,
      created_at: 1_797_521_400,
    });
    api.vaultBackupRestore.mockResolvedValue(status);
    api.vaultBackupDelete.mockResolvedValue([]);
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

  it("enregistre les réglages généraux à chaque changement", async () => {
    const { onsettingsupdated } = renderView();

    await fireEvent.change(screen.getByLabelText(/Verrouillage automatique/i), {
      target: { value: "15" },
    });
    await waitFor(() => {
      expect(api.settingsUpdate).toHaveBeenCalledWith({
        clipboard_clear_seconds: 20,
        auto_lock_minutes: 15,
        clear_clipboard_on_lock: true,
      });
    });
    expect(onsettingsupdated).toHaveBeenCalled();

    await fireEvent.change(
      screen.getByLabelText(/Délai d’effacement du presse-papiers/i),
      { target: { value: "60" } },
    );
    await waitFor(() => {
      expect(api.settingsUpdate).toHaveBeenLastCalledWith({
        clipboard_clear_seconds: 60,
        auto_lock_minutes: 15,
        clear_clipboard_on_lock: true,
      });
    });

    await fireEvent.click(
      screen.getByLabelText(/Effacer le presse-papiers au verrouillage/i),
    );
    await waitFor(() => {
      expect(api.settingsUpdate).toHaveBeenLastCalledWith({
        clipboard_clear_seconds: 60,
        auto_lock_minutes: 15,
        clear_clipboard_on_lock: false,
      });
    });
    expect(screen.getByRole("status")).toHaveTextContent(
      /Réglages enregistrés/i,
    );
  });

  it("change les facteurs de protection et restaure le backup", async () => {
    const { onvaultchanged } = renderView();

    await fireEvent.input(
      screen.getByLabelText(/Nouveau mot de passe maître/i),
      { target: { value: "nouveau-pw" } },
    );
    await fireEvent.input(screen.getByLabelText(/Confirmer le mot de passe/i), {
      target: { value: "nouveau-pw" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: /Appliquer le nouveau facteur/i }),
    );

    await waitFor(() => {
      expect(api.vaultRekey).toHaveBeenCalledWith("nouveau-pw", null, true);
    });
    expect(onvaultchanged).toHaveBeenCalledTimes(1);
    await waitFor(() =>
      expect(screen.getByRole("status")).toHaveTextContent(
        /Facteurs de protection mis à jour/i,
      ),
    );

    await fireEvent.click(
      screen.getByRole("button", { name: /Restaurer la sauvegarde/i }),
    );
    await waitFor(() => expect(api.vaultRestoreBackup).toHaveBeenCalled());
    expect(onvaultchanged).toHaveBeenCalledTimes(2);
    await waitFor(() =>
      expect(screen.getByRole("status")).toHaveTextContent(
        /Sauvegarde restaurée/i,
      ),
    );
  });

  it("ordonne rekey, notification, rechargement des sauvegardes et message", async () => {
    const rekeyPending = deferred<void>();
    const changedPending = deferred<void>();
    const reloadPending = deferred<BackupInfo[]>();
    const events: string[] = [];

    api.vaultBackupList
      .mockResolvedValueOnce([]) // chargement au montage
      .mockResolvedValueOnce([]) // comptage avant le rekey
      .mockImplementationOnce(() => {
        events.push("reload");
        return reloadPending.promise;
      });
    api.vaultRekey.mockImplementationOnce(() => {
      events.push("api");
      return rekeyPending.promise;
    });

    const { onvaultchanged } = renderView(
      {},
      { status: "ready", report: emptyReport },
      () => {
        events.push("onvaultchanged");
        return changedPending.promise;
      },
    );

    await fireEvent.input(
      screen.getByLabelText(/Nouveau mot de passe maître/i),
      { target: { value: "nouveau-pw" } },
    );
    await fireEvent.input(screen.getByLabelText(/Confirmer le mot de passe/i), {
      target: { value: "nouveau-pw" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: /Appliquer le nouveau facteur/i }),
    );

    await waitFor(() => expect(api.vaultRekey).toHaveBeenCalledTimes(1));
    expect(events).toEqual(["api"]);
    expect(
      screen.queryByText(/Facteurs de protection mis à jour/),
    ).not.toBeInTheDocument();

    rekeyPending.resolve();
    await waitFor(() => expect(onvaultchanged).toHaveBeenCalledTimes(1));
    expect(events).toEqual(["api", "onvaultchanged"]);
    expect(api.vaultBackupList).toHaveBeenCalledTimes(2);

    changedPending.resolve();
    await waitFor(() => expect(api.vaultBackupList).toHaveBeenCalledTimes(3));
    expect(events).toEqual(["api", "onvaultchanged", "reload"]);
    expect(
      screen.queryByText(/Facteurs de protection mis à jour/),
    ).not.toBeInTheDocument();

    reloadPending.resolve([]);
    expect(await screen.findByRole("status")).toHaveTextContent(
      /Facteurs de protection mis à jour/,
    );
  });

  it("crée, liste, restaure et supprime les instantanés .bak horodatés", async () => {
    const snapshot = {
      name: "coffre.kdbx.2026-12-17-153000.bak",
      size_bytes: 2048,
      created_at: 1_797_521_400,
    };
    api.vaultBackupList.mockResolvedValue([snapshot]);
    api.vaultBackupDelete.mockResolvedValue([]);
    const { onvaultchanged } = renderView();

    expect(
      await screen.findByText("17/12/2026 à 15:30:00 UTC"),
    ).toBeInTheDocument();
    expect(screen.getByText(/2 Ko/i)).toBeInTheDocument();

    await fireEvent.click(
      screen.getByRole("button", { name: /Créer un \.bak maintenant/i }),
    );
    await waitFor(() => expect(api.vaultBackupCreate).toHaveBeenCalled());
    expect(onvaultchanged).toHaveBeenCalledTimes(1);
    expect(await screen.findByRole("status")).toHaveTextContent(
      /Sauvegarde coffre\.kdbx\.2026-12-17-153000\.bak créée/,
    );

    await fireEvent.click(
      screen.getByRole("button", {
        name: `Restaurer la sauvegarde ${snapshot.name}`,
      }),
    );
    await waitFor(() =>
      expect(api.vaultBackupRestore).toHaveBeenCalledWith(snapshot.name),
    );
    expect(onvaultchanged).toHaveBeenCalledTimes(2);
    expect(await screen.findByRole("status")).toHaveTextContent(/restaurée/);

    await fireEvent.click(
      screen.getByRole("button", {
        name: `Supprimer la sauvegarde ${snapshot.name}`,
      }),
    );
    await waitFor(() =>
      expect(api.vaultBackupDelete).toHaveBeenCalledWith(snapshot.name),
    );
    expect(await screen.findByRole("status")).toHaveTextContent(/supprimée/);
  });

  it("demande explicitement de conserver ou supprimer les instantanés au rekey", async () => {
    api.vaultBackupList.mockResolvedValue([
      {
        name: "coffre.kdbx.2026-12-17-153000.bak",
        size_bytes: 2048,
        created_at: 1_797_521_400,
      },
    ]);
    const confirmSpy = vi
      .spyOn(window, "confirm")
      .mockReturnValueOnce(true) // changer le facteur
      .mockReturnValueOnce(false); // conserver les instantanés
    renderView();

    await fireEvent.input(
      screen.getByLabelText(/Nouveau mot de passe maître/i),
      { target: { value: "nouveau-pw" } },
    );
    await fireEvent.input(screen.getByLabelText(/Confirmer le mot de passe/i), {
      target: { value: "nouveau-pw" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: /Appliquer le nouveau facteur/i }),
    );

    await waitFor(() =>
      expect(api.vaultRekey).toHaveBeenCalledWith("nouveau-pw", null, false),
    );
    expect(confirmSpy).toHaveBeenCalledTimes(2);
    expect(await screen.findByRole("status")).toHaveTextContent(
      /instantanés horodatés conservés/i,
    );
  });

  it("refuse des mots de passe différents", async () => {
    renderView();
    await fireEvent.input(
      screen.getByLabelText(/Nouveau mot de passe maître/i),
      { target: { value: "a" } },
    );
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
    const { onvaultchanged } = renderView();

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

  it("affiche l'audit, ouvre la vue À vérifier et verrouille", async () => {
    const report: AuditReport = {
      total_entries: 3,
      weak: [
        {
          uuid: "u1",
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
              uuid: "u2",
              title: "Réutilisé 1",
              username: null,
              group: "Banque",
              score: 4,
              length: 24,
            },
            {
              uuid: "u3",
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
    };
    const onviewreview = vi.fn();
    const onlocknow = vi.fn();
    render(SettingsView, {
      props: {
        settings: defaults,
        vaultStatus: status,
        auditState: { status: "ready", report },
        onsettingsupdated: vi.fn(),
        onvaultchanged: vi.fn(),
        onlocknow,
        onviewreview,
        onauditretry: vi.fn(),
      },
    });
    expect(
      screen.getByText(/1 faible\(s\), 1 mot\(s\) de passe réutilisé\(s\)/),
    ).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: /Voir/i }));
    expect(onviewreview).toHaveBeenCalled();
    await fireEvent.click(
      screen.getByRole("button", { name: /Verrouiller/i }),
    );
    expect(onlocknow).toHaveBeenCalled();
    expect(screen.getByText(/Have I Been Pwned/i)).toBeInTheDocument();
  });

  it("distingue une analyse en cours d’une analyse en erreur", async () => {
    const loading = renderView({}, { status: "loading" });
    expect(screen.getByRole("status")).toHaveTextContent(/en cours/i);
    expect(screen.queryByRole("button", { name: /Voir/i })).not.toBeInTheDocument();
    loading.unmount();

    const { onauditretry } = renderView(
      {},
      { status: "error", message: "coffre illisible" },
    );
    expect(screen.getByRole("alert")).toHaveTextContent(
      /Analyse impossible : coffre illisible/,
    );
    expect(
      screen.queryByText(/Analyse locale du coffre en cours/i),
    ).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: /Réessayer/i }));
    expect(onauditretry).toHaveBeenCalledOnce();
  });

  it("ignore une sauvegarde terminée après destruction", async () => {
    const pending = deferred<BackupInfo>();
    api.vaultBackupCreate.mockReturnValueOnce(pending.promise);
    const { onvaultchanged, unmount } = renderView();

    await fireEvent.click(
      screen.getByRole("button", { name: /Créer un \.bak maintenant/i }),
    );
    await waitFor(() => expect(api.vaultBackupCreate).toHaveBeenCalled());
    unmount();
    pending.resolve({
      name: "coffre.kdbx.2026-12-17-153000.bak",
      size_bytes: 2048,
      created_at: 1_797_521_400,
    });
    await new Promise((resolve) => setTimeout(resolve, 20));

    expect(onvaultchanged).not.toHaveBeenCalled();
    expect(api.vaultBackupList).toHaveBeenCalledTimes(1);
  });

  it("change le thème via les cartes Apparence", async () => {
    renderView();
    const dark = screen.getByRole("radio", { name: /Sombre/i });
    await fireEvent.click(dark);
    expect(document.documentElement.dataset.scheme).toBe("encre");
    const light = screen.getByRole("radio", { name: /Clair/i });
    await fireEvent.click(light);
    expect(document.documentElement.dataset.scheme).toBe("calcaire");
  });
});
