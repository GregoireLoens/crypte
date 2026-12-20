import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import Page from "./+page.svelte";
import type { EntryDetails, EntryInfo, GroupInfo, VaultStatus } from "#lib/types.ts";

const api = vi.hoisted(() => ({
  vaultStatus: vi.fn(),
  settingsGet: vi.fn(),
  settingsUpdate: vi.fn(),
  vaultLock: vi.fn(),
  vaultSave: vi.fn(),
  vaultRekey: vi.fn(),
  vaultRestoreBackup: vi.fn(),
  vaultBackupList: vi.fn(),
  vaultBackupCreate: vi.fn(),
  vaultBackupRestore: vi.fn(),
  vaultBackupDelete: vi.fn(),
  vaultAudit: vi.fn(),
  vaultExport: vi.fn(),
  vaultImport: vi.fn(),
  lastVaultPath: vi.fn(),
  keyfileForVault: vi.fn(),
  keyfileCheck: vi.fn(),
  keyfileGenerate: vi.fn(),
  vaultCreate: vi.fn(),
  vaultOpen: vi.fn(),
  entriesList: vi.fn(),
  entriesSearch: vi.fn(),
  entryGet: vi.fn(),
  entryAdd: vi.fn(),
  entryUpdate: vi.fn(),
  entryMove: vi.fn(),
  entryDelete: vi.fn(),
  entryTotp: vi.fn(),
  entryRestoreHistory: vi.fn(),
  entryAttachmentAdd: vi.fn(),
  entryAttachmentExport: vi.fn(),
  entryAttachmentRemove: vi.fn(),
  groupsList: vi.fn(),
  groupCreate: vi.fn(),
  groupRename: vi.fn(),
  groupDelete: vi.fn(),
  generatePassword: vi.fn(),
  passwordStrength: vi.fn(),
}));

const clipboard = vi.hoisted(() => ({
  clearClipboardNow: vi.fn(),
  setClipboardClearSeconds: vi.fn(),
  copyWithAutoClear: vi.fn(),
}));

const dialog = vi.hoisted(() => ({
  open: vi.fn(),
  save: vi.fn(),
}));

const windowApi = vi.hoisted(() => ({
  onCloseRequested: vi.fn(),
  getCurrentWindow: vi.fn(),
}));

vi.mock("#lib/api.ts", () => api);
vi.mock("#lib/clipboard.ts", () => clipboard);
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: dialog.open,
  save: dialog.save,
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: windowApi.getCurrentWindow,
}));

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function makeStatus(overrides: Partial<VaultStatus> = {}): VaultStatus {
  return {
    path: "/tmp/coffre.kdbx",
    dirty: false,
    keyfile: null,
    backup_available: true,
    ...overrides,
  };
}

const entry: EntryInfo = {
  uuid: "11111111-1111-4111-8111-111111111111",
  title: "GitHub",
  username: "alice",
  url: "https://github.com",
  group: "Internet",
  tags: [],
  favorite: false,
  has_totp: false,
};

const otherEntry: EntryInfo = {
  uuid: "22222222-2222-4222-8222-222222222222",
  title: "GitLab",
  username: "bob",
  url: "https://gitlab.com",
  group: "Internet",
  tags: [],
  favorite: false,
  has_totp: false,
};

const details: EntryDetails = {
  info: entry,
  password: "s3cr3t!",
  notes: null,
  custom_fields: [],
  otp: null,
  attachments: [],
  history: [],
};

const groups: GroupInfo[] = [
  { name: "Internet", path: "Internet", depth: 0, entries: 1, total_entries: 1 },
];

let currentEntries: EntryInfo[];

describe("page principale", () => {
  beforeEach(() => {
    for (const fn of Object.values(api)) fn.mockReset();
    clipboard.clearClipboardNow.mockReset().mockResolvedValue(undefined);
    clipboard.setClipboardClearSeconds.mockReset();
    dialog.open.mockReset();
    dialog.save.mockReset();
    windowApi.onCloseRequested.mockReset().mockResolvedValue(() => {});
    windowApi.getCurrentWindow.mockReset().mockReturnValue({
      onCloseRequested: windowApi.onCloseRequested,
    });
    currentEntries = [entry];

    api.settingsGet.mockResolvedValue({
      clipboard_clear_seconds: 20,
      auto_lock_minutes: 5,
      clear_clipboard_on_lock: true,
    });
    api.lastVaultPath.mockResolvedValue(null);
    api.keyfileForVault.mockResolvedValue(null);
    api.vaultStatus.mockResolvedValue(makeStatus());
    api.vaultOpen.mockResolvedValue(makeStatus());
    api.entriesList.mockImplementation(async () => currentEntries);
    api.entriesSearch.mockImplementation(async (query: string) => {
      const normalized = query.toLowerCase();
      return currentEntries.filter((item) =>
        `${item.title} ${item.username ?? ""} ${item.url ?? ""}`
          .toLowerCase()
          .includes(normalized),
      );
    });
    api.groupsList.mockResolvedValue(groups);
    api.entryGet.mockImplementation(async (uuid: string) => ({
      ...details,
      info: currentEntries.find((item) => item.uuid === uuid) ?? entry,
    }));
    api.generatePassword.mockResolvedValue("Gen3rated-Passw0rd!");
    api.passwordStrength.mockResolvedValue({ score: 4, bits: 110 });
    api.vaultSave.mockResolvedValue(makeStatus());
    api.vaultLock.mockResolvedValue(undefined);
    api.vaultBackupList.mockResolvedValue([]);
    api.vaultBackupCreate.mockResolvedValue({
      name: "coffre.kdbx.2026-12-17-153000.bak",
      size_bytes: 2048,
      created_at: 1_797_521_400,
    });
    api.vaultBackupRestore.mockResolvedValue(makeStatus());
    api.vaultBackupDelete.mockResolvedValue([]);
    api.vaultAudit.mockResolvedValue({
      total_entries: 0,
      weak: [],
      reused: [],
      old: [],
      without_totp: 0,
    });
    vi.spyOn(window, "confirm").mockReturnValue(true);
  });

  it("charge le coffre, affiche la liste et ouvre le détail", async () => {
    render(Page);
    expect(await screen.findByText("GitHub")).toBeInTheDocument();
    expect(api.settingsGet).toHaveBeenCalled();
    expect(clipboard.setClipboardClearSeconds).toHaveBeenCalledWith(20);
    expect(windowApi.onCloseRequested).toHaveBeenCalled();

    const button = screen.getByText("GitHub").closest("button");
    expect(button).not.toBeNull();
    await fireEvent.click(button!);
    await waitFor(() =>
      expect(api.entryGet).toHaveBeenCalledWith(entry.uuid),
    );
    expect(await screen.findByText("Identifiants")).toBeInTheDocument();
    expect(screen.getAllByText("alice").length).toBeGreaterThanOrEqual(2);
  });

  it("crée une sauvegarde rapide depuis la barre supérieure", async () => {
    render(Page);
    await screen.findByText("GitHub");

    await fireEvent.click(
      screen.getByRole("button", { name: /Créer une sauvegarde \.bak/i }),
    );
    await waitFor(() => expect(api.vaultBackupCreate).toHaveBeenCalled());
    expect(await screen.findByText(/Sauvegarde créée/)).toBeInTheDocument();
  });

  it("crée une entrée depuis l'éditeur", async () => {
    const newUuid = "22222222-2222-4222-8222-222222222222";
    api.entryAdd.mockImplementation(async (_group, draft) => {
      const created: EntryInfo = {
        uuid: newUuid,
        title: draft.title,
        username: draft.username ?? null,
        url: draft.url ?? null,
        group: "",
        tags: draft.tags ?? [],
        favorite: Boolean(draft.favorite),
        has_totp: Boolean(draft.otp),
      };
      currentEntries = [...currentEntries, created];
      api.entryGet.mockResolvedValue({
        info: created,
        password: draft.password ?? null,
        notes: draft.notes ?? null,
        custom_fields: draft.custom_fields ?? [],
        otp: draft.otp ?? null,
        attachments: [],
        history: [],
      });
      return newUuid;
    });

    render(Page);
    await screen.findByText("GitHub");
    const addButtons = screen.getAllByRole("button", {
      name: /Nouvelle entrée/i,
    });
    await fireEvent.click(addButtons[0]);

    await fireEvent.input(screen.getByLabelText(/Nom de l’entrée/i), {
      target: { value: "Nouveau compte" },
    });
    await fireEvent.input(screen.getByLabelText(/^Identifiant$/i), {
      target: { value: "bob" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: /Ajouter au coffre/i }),
    );

    await waitFor(() => expect(api.entryAdd).toHaveBeenCalled());
    const [group, draft] = api.entryAdd.mock.calls[0];
    expect(group).toBe("");
    expect(draft).toMatchObject({ title: "Nouveau compte", username: "bob" });
    expect(await screen.findByText("Nouveau compte")).toBeInTheDocument();
  });

  it("demande à enregistrer les modifications avant de verrouiller", async () => {
    api.vaultStatus.mockResolvedValue(makeStatus({ dirty: true }));
    render(Page);
    await screen.findByText("GitHub");

    const lockButtons = screen.getAllByTitle("Verrouiller le coffre");
    await fireEvent.click(lockButtons[0]);

    await waitFor(() => expect(api.vaultSave).toHaveBeenCalled());
    await waitFor(() => expect(api.vaultLock).toHaveBeenCalled());
    expect(clipboard.clearClipboardNow).toHaveBeenCalled();
    expect(
      await screen.findByText(/Bienvenue dans Crypte/i),
    ).toBeInTheDocument();
  });

  it("ouvre la vue Réglages & sécurité", async () => {
    render(Page);
    await screen.findByText("GitHub");
    await fireEvent.click(screen.getByTitle("Réglages"));
    expect(
      await screen.findByRole("heading", { name: "Apparence" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: /Facteurs de protection/i }),
    ).toBeInTheDocument();
    expect(api.vaultAudit).toHaveBeenCalled();
  });

  it("affiche les favoris, l'audit et la palette de commandes", async () => {
    const reviewEntry: EntryInfo = {
      ...entry,
      uuid: "33333333-3333-4333-8333-333333333333",
      title: "Faible",
      favorite: true,
      last_modified: Math.floor(Date.now() / 1000),
    };
    currentEntries = [entry, reviewEntry];
    api.vaultAudit.mockResolvedValue({
      total_entries: 2,
      weak: [
        {
          uuid: reviewEntry.uuid,
          title: "Faible",
          username: "alice",
          group: "Internet",
          score: 1,
          length: 8,
        },
      ],
      reused: [],
      old: [],
      without_totp: 2,
    });
    render(Page);
    await screen.findByText("Faible");
    expect(screen.getByTitle("Favoris").textContent).toContain("Favoris");
    await fireEvent.click(screen.getByTitle("À vérifier"));
    expect(screen.getAllByRole("button", { name: /Faible/ }).length).toBeGreaterThan(0);
    await fireEvent.click(screen.getByTitle("Récents"));
    expect(screen.getAllByText("Faible").length).toBeGreaterThan(0);
    await fireEvent.click(
      screen.getByRole("button", { name: /Rechercher une entrée/ }),
    );
    expect(
      await screen.findByRole("dialog", { name: "Palette de commandes" }),
    ).toBeInTheDocument();
  });

  it("garde le coffre canonique pendant une recherche et ignore les réponses obsolètes", async () => {
    const favoriteEntry = { ...entry, favorite: true };
    currentEntries = [favoriteEntry, otherEntry];
    const first = deferred<EntryInfo[]>();
    const second = deferred<EntryInfo[]>();
    api.entriesSearch
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    render(Page);
    await screen.findByText("GitLab");

    const input = screen.getByLabelText("Rechercher dans le coffre");
    await fireEvent.input(input, { target: { value: "GitHub" } });
    await new Promise((resolve) => setTimeout(resolve, 225));
    await waitFor(() => expect(api.entriesSearch).toHaveBeenCalledTimes(1));
    await fireEvent.input(input, { target: { value: "GitLab" } });
    await new Promise((resolve) => setTimeout(resolve, 225));
    await waitFor(() => expect(api.entriesSearch).toHaveBeenCalledTimes(2));

    second.resolve([otherEntry]);
    expect(
      await screen.findByText("1 résultat pour « GitLab »"),
    ).toBeInTheDocument();
    expect(screen.getAllByTitle("Toutes les entrées")[0].textContent).toContain("2");
    expect(screen.getByTitle("Favoris").textContent).toContain("1");

    first.resolve([favoriteEntry]);
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(screen.getByText("1 résultat pour « GitLab »")).toBeInTheDocument();
    expect(screen.queryByText("1 résultat pour « GitHub »")).not.toBeInTheDocument();

    await fireEvent.click(
      screen.getByRole("button", { name: /Rechercher une entrée/ }),
    );
    const palette = await screen.findByRole("dialog", {
      name: "Palette de commandes",
    });
    expect(within(palette).getByText("GitHub")).toBeInTheDocument();
    expect(within(palette).getByText("GitLab")).toBeInTheDocument();
    await fireEvent.click(palette);
    await waitFor(() =>
      expect(
        screen.queryByRole("dialog", { name: "Palette de commandes" }),
      ).not.toBeInTheDocument(),
    );

    await fireEvent.click(screen.getByTitle("Générateur de mots de passe"));
    const target = await screen.findByLabelText(/Entrée à mettre à jour/);
    expect(within(target).getByRole("option", { name: "GitHub" })).toBeInTheDocument();
    expect(within(target).getByRole("option", { name: "GitLab" })).toBeInTheDocument();
  });

  it("affiche une erreur d’audit et permet de la relancer", async () => {
    api.vaultAudit.mockRejectedValueOnce(new Error("audit indisponible"));
    render(Page);
    await screen.findByText("GitHub");

    await fireEvent.click(screen.getByTitle("À vérifier"));
    expect(await screen.findByText("Analyse impossible")).toBeInTheDocument();
    expect(screen.queryByText("Tout est en ordre")).not.toBeInTheDocument();

    await fireEvent.click(screen.getByTitle("Réglages"));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      /Analyse impossible/,
    );
    await fireEvent.click(screen.getByRole("button", { name: /Réessayer/ }));
    await waitFor(() => expect(api.vaultAudit).toHaveBeenCalledTimes(2));
    expect(await screen.findByText(/0 faible\(s\)/)).toBeInTheDocument();
  });

  it("purge les brouillons sans les réafficher après déverrouillage", async () => {
    api.lastVaultPath.mockResolvedValue("/tmp/coffre.kdbx");
    render(Page);
    await screen.findByText("GitHub");

    const editButtons = await screen.findAllByTitle("Modifier l’entrée");
    await fireEvent.click(editButtons[0]);
    await fireEvent.input(screen.getByLabelText(/^Mot de passe$/), {
      target: { value: "brouillon-secret" },
    });
    await fireEvent.click(screen.getAllByTitle("Verrouiller le coffre")[0]);

    const unlockButton = await screen.findByRole("button", {
      name: "Déverrouiller",
    });
    expect(screen.queryByDisplayValue("brouillon-secret")).not.toBeInTheDocument();
    await fireEvent.input(screen.getByLabelText(/Mot de passe maître/), {
      target: { value: "master" },
    });
    await fireEvent.click(unlockButton);
    await waitFor(() => expect(api.vaultOpen).toHaveBeenCalled());
    await screen.findAllByText("GitHub");

    expect(
      screen.queryByRole("dialog", { name: "Modifier l’entrée" }),
    ).not.toBeInTheDocument();
    expect(screen.queryByDisplayValue("brouillon-secret")).not.toBeInTheDocument();
  });

  it("ignore une ancienne réponse après verrouillage et réouverture", async () => {
    api.lastVaultPath.mockResolvedValue("/tmp/coffre.kdbx");
    render(Page);
    await screen.findByText("GitHub");

    const pending = deferred<EntryInfo[]>();
    api.entriesList.mockReturnValueOnce(pending.promise);
    await fireEvent.click(
      screen.getByRole("button", { name: /Créer une sauvegarde \.bak/i }),
    );
    await waitFor(() => expect(api.entriesList).toHaveBeenCalledTimes(2));

    await fireEvent.click(screen.getAllByTitle("Verrouiller le coffre")[0]);
    const unlockButton = await screen.findByRole("button", {
      name: "Déverrouiller",
    });
    await fireEvent.input(screen.getByLabelText(/Mot de passe maître/), {
      target: { value: "master" },
    });
    await fireEvent.click(unlockButton);
    await waitFor(() => expect(api.entriesList).toHaveBeenCalledTimes(3));
    await screen.findAllByText("GitHub");

    pending.resolve([
      { ...otherEntry, uuid: "ancienne", title: "Ancienne entrée" },
    ]);
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(screen.queryByText("Ancienne entrée")).not.toBeInTheDocument();
    expect(screen.getAllByText("GitHub").length).toBeGreaterThan(0);
  });

  it("efface une recherche sans recharger le coffre ni exécuter le debounce", async () => {
    render(Page);
    await screen.findByText("GitHub");
    const initialLoads = api.entriesList.mock.calls.length;
    const input = screen.getByLabelText("Rechercher dans le coffre");

    await fireEvent.input(input, { target: { value: "GitHub" } });
    await fireEvent.click(
      screen.getByRole("button", { name: "Effacer la recherche" }),
    );
    await new Promise((resolve) => setTimeout(resolve, 225));

    expect(input).toHaveValue("");
    expect(api.entriesSearch).not.toHaveBeenCalled();
    expect(api.entriesList).toHaveBeenCalledTimes(initialLoads);
    expect(screen.getAllByText("GitHub").length).toBeGreaterThan(0);
  });

  it("conserve la création inline d’un dossier dans la barre latérale", async () => {
    api.groupCreate.mockResolvedValue(undefined);
    render(Page);
    await screen.findByText("GitHub");

    await fireEvent.click(
      screen.getAllByRole("button", { name: "Nouveau dossier" })[0],
    );
    const input = screen.getByLabelText("Nom du nouveau dossier");
    await fireEvent.input(input, { target: { value: "Archive" } });
    await fireEvent.keyDown(input, { key: "Enter" });

    await waitFor(() => expect(api.groupCreate).toHaveBeenCalledWith("Archive"));
  });

  it("conserve le renommage inline d’un dossier dans la barre latérale", async () => {
    api.groupRename.mockResolvedValue(undefined);
    render(Page);
    await screen.findByText("GitHub");

    await fireEvent.click(
      screen.getByRole("button", { name: "Renommer Internet" }),
    );
    const input = screen.getByLabelText("Nouveau nom du dossier");
    await fireEvent.input(input, { target: { value: "Web" } });
    await fireEvent.keyDown(input, { key: "Enter" });

    await waitFor(() =>
      expect(api.groupRename).toHaveBeenCalledWith("Internet", "Web"),
    );
  });
});
