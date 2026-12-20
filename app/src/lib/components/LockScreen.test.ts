import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import LockScreen from "./LockScreen.svelte";

const api = vi.hoisted(() => ({
  lastVaultPath: vi.fn(),
  keyfileForVault: vi.fn(),
  keyfileCheck: vi.fn(),
  keyfileGenerate: vi.fn(),
  vaultCreate: vi.fn(),
  vaultOpen: vi.fn(),
}));
const dialog = vi.hoisted(() => ({ open: vi.fn(), save: vi.fn() }));

vi.mock("#lib/api.ts", () => api);
vi.mock("@tauri-apps/plugin-dialog", () => dialog);

const LAST_VAULT_KEY = "crypte-last-vault";

function deferred<T>() {
  let resolve!: (value: T | PromiseLike<T>) => void;
  const promise = new Promise<T>((res) => {
    resolve = res;
  });
  return { promise, resolve };
}

beforeEach(() => {
  for (const fn of Object.values(api)) fn.mockReset();
  dialog.open.mockReset().mockResolvedValue(null);
  dialog.save.mockReset().mockResolvedValue("/tmp/nouveau.kdbx");
  api.lastVaultPath.mockResolvedValue(null);
  api.keyfileForVault.mockResolvedValue(null);
  api.keyfileCheck.mockResolvedValue(undefined);
  api.keyfileGenerate.mockResolvedValue(undefined);
  api.vaultCreate.mockResolvedValue(undefined);
  api.vaultOpen.mockResolvedValue(undefined);
  localStorage.clear();
});

function renderScreen(onUnlocked = vi.fn()) {
  render(LockScreen, { props: { onUnlocked } });
  return onUnlocked;
}

async function renderChoose(onUnlocked = vi.fn()) {
  const callback = renderScreen(onUnlocked);
  await waitFor(() => expect(api.lastVaultPath).toHaveBeenCalledTimes(1));
  return callback;
}

async function openCreate(onUnlocked = vi.fn()) {
  const callback = await renderChoose(onUnlocked);
  await fireEvent.click(screen.getByRole("button", { name: /Créer un coffre/ }));
  await screen.findByRole("heading", { name: "Créez votre coffre" });
  return callback;
}

async function createVault() {
  render(LockScreen, { props: { onUnlocked: vi.fn() } });
  await fireEvent.click(screen.getByRole("button", { name: /Créer un coffre/ }));
  await fireEvent.input(screen.getByLabelText(/Mot de passe maître/), {
    target: { value: "master" },
  });
  await fireEvent.input(screen.getByLabelText(/Confirmation/), {
    target: { value: "master" },
  });
  await fireEvent.click(screen.getByRole("button", { name: /Créer et ouvrir/ }));
  await waitFor(() => expect(api.vaultCreate).toHaveBeenCalled());
}

describe("LockScreen — erreurs typées", () => {
  it("propose l’ouverture existante sur le code already_exists", async () => {
    api.vaultCreate.mockRejectedValue({
      code: "already_exists",
      message: "création refusée",
    });
    await createVault();
    expect(
      await screen.findByRole("button", { name: /Ouvrir ce coffre existant/ }),
    ).toBeInTheDocument();
  });

  it("ne déduit plus le cas métier du texte du message", async () => {
    api.vaultCreate.mockRejectedValue({
      code: "internal",
      message: "le fichier existe déjà dans ce texte sans signification métier",
    });
    await createVault();
    expect(await screen.findByRole("alert")).toHaveTextContent(
      /sans signification métier/,
    );
    expect(
      screen.queryByRole("button", { name: /Ouvrir ce coffre existant/ }),
    ).not.toBeInTheDocument();
  });

  it("bascule sur l’ouverture après already_exists sans conserver les secrets", async () => {
    api.vaultCreate.mockRejectedValue({
      code: "already_exists",
      message: "création refusée",
    });
    await createVault();
    await fireEvent.click(
      await screen.findByRole("button", { name: /Ouvrir ce coffre existant/ }),
    );

    await screen.findByRole("heading", {
      name: "Déverrouillez votre coffre",
    });
    await waitFor(() =>
      expect(api.keyfileForVault).toHaveBeenCalledWith("/tmp/nouveau.kdbx"),
    );
    expect(screen.getByLabelText(/Mot de passe maître/)).toHaveValue("");
    expect(screen.queryByLabelText(/Confirmation/)).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("affiche une erreur d’ouverture typée sans déclencher onUnlocked", async () => {
    api.lastVaultPath.mockResolvedValue("/tmp/existant.kdbx");
    api.vaultOpen.mockRejectedValue({
      code: "wrong_key",
      message: "Clé refusée par le coffre",
    });
    const onUnlocked = renderScreen();
    await screen.findByRole("heading", {
      name: "Déverrouillez votre coffre",
    });
    await waitFor(() =>
      expect(api.keyfileForVault).toHaveBeenCalledWith("/tmp/existant.kdbx"),
    );

    const input = screen.getByLabelText(/Mot de passe maître/);
    await fireEvent.input(input, { target: { value: "mauvais" } });
    await fireEvent.click(
      screen.getByRole("button", { name: /Déverrouiller/ }),
    );

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Clé refusée par le coffre",
    );
    expect(input).toHaveValue("");
    expect(onUnlocked).not.toHaveBeenCalled();
    expect(localStorage.getItem(LAST_VAULT_KEY)).toBeNull();
    expect(
      screen.queryByRole("button", { name: /Ouvrir ce coffre existant/ }),
    ).not.toBeInTheDocument();
  });
});

describe("LockScreen — parcours et persistance", () => {
  it("affiche choose puis ouvre le coffre sélectionné", async () => {
    const onUnlocked = await renderChoose();
    expect(
      screen.getByRole("heading", { name: "Bienvenue dans Crypte" }),
    ).toBeInTheDocument();

    dialog.open.mockResolvedValue("/tmp/existant.kdbx");
    await fireEvent.click(
      screen.getByRole("button", { name: /Ouvrir un coffre/ }),
    );
    await screen.findByRole("heading", {
      name: "Déverrouillez votre coffre",
    });
    expect(dialog.open).toHaveBeenCalledWith(
      expect.objectContaining({
        title: "Ouvrir un coffre",
        multiple: false,
      }),
    );
    await waitFor(() =>
      expect(api.keyfileForVault).toHaveBeenCalledWith("/tmp/existant.kdbx"),
    );

    await fireEvent.input(screen.getByLabelText(/Mot de passe maître/), {
      target: { value: "master" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: /Déverrouiller/ }),
    );
    await waitFor(() =>
      expect(api.vaultOpen).toHaveBeenCalledWith(
        "/tmp/existant.kdbx",
        "master",
        null,
      ),
    );
    expect(onUnlocked).toHaveBeenCalledTimes(1);
    expect(localStorage.getItem(LAST_VAULT_KEY)).toBe("/tmp/existant.kdbx");
  });

  it("valide puis crée un coffre et mémorise uniquement son chemin", async () => {
    const onUnlocked = await openCreate();
    expect(screen.getByText("/tmp/nouveau.kdbx")).toBeInTheDocument();

    const submit = screen.getByRole("button", { name: /Créer et ouvrir/ });
    await fireEvent.click(submit);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Mot de passe maître ou fichier clé requis.",
    );
    expect(api.vaultCreate).not.toHaveBeenCalled();

    await fireEvent.input(screen.getByLabelText(/Mot de passe maître/), {
      target: { value: "master" },
    });
    await fireEvent.input(screen.getByLabelText(/Confirmation/), {
      target: { value: "autre" },
    });
    await fireEvent.click(submit);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Les mots de passe ne correspondent pas.",
    );
    expect(api.vaultCreate).not.toHaveBeenCalled();

    await fireEvent.input(screen.getByLabelText(/Confirmation/), {
      target: { value: "master" },
    });
    await fireEvent.click(submit);
    await waitFor(() =>
      expect(api.vaultCreate).toHaveBeenCalledWith(
        "/tmp/nouveau.kdbx",
        "master",
        null,
      ),
    );
    expect(onUnlocked).toHaveBeenCalledTimes(1);
    expect(localStorage.getItem(LAST_VAULT_KEY)).toBe("/tmp/nouveau.kdbx");
    expect(localStorage.getItem(LAST_VAULT_KEY)).not.toContain("master");
  });

  it("privilégie le chemin backend et lui associe son fichier clé", async () => {
    localStorage.setItem(LAST_VAULT_KEY, "/tmp/local.kdbx");
    api.lastVaultPath.mockResolvedValue("/tmp/backend.kdbx");
    api.keyfileForVault.mockResolvedValue("/tmp/backend.key");
    renderScreen();

    await screen.findByRole("heading", {
      name: "Déverrouillez votre coffre",
    });
    await screen.findByText("backend.key");
    expect(screen.getByText("/tmp/backend.kdbx")).toBeInTheDocument();
    expect(screen.queryByText("/tmp/local.kdbx")).not.toBeInTheDocument();
    expect(api.keyfileForVault).toHaveBeenCalledTimes(1);
    expect(api.keyfileForVault).toHaveBeenCalledWith("/tmp/backend.kdbx");
  });

  it("utilise le repli localStorage et ouvre avec le seul fichier clé associé", async () => {
    localStorage.setItem(LAST_VAULT_KEY, "/tmp/local.kdbx");
    api.lastVaultPath.mockRejectedValue(new Error("backend indisponible"));
    api.keyfileForVault.mockResolvedValue("/tmp/local.key");
    const onUnlocked = renderScreen();

    await screen.findByRole("heading", {
      name: "Déverrouillez votre coffre",
    });
    await screen.findByText("local.key");
    expect(api.keyfileForVault).toHaveBeenCalledWith("/tmp/local.kdbx");
    expect(screen.getByLabelText(/Mot de passe maître/)).toHaveValue("");

    await fireEvent.click(
      screen.getByRole("button", { name: /Déverrouiller/ }),
    );
    await waitFor(() =>
      expect(api.vaultOpen).toHaveBeenCalledWith(
        "/tmp/local.kdbx",
        "",
        "/tmp/local.key",
      ),
    );
    expect(onUnlocked).toHaveBeenCalledTimes(1);
    expect(localStorage.getItem(LAST_VAULT_KEY)).toBe("/tmp/local.kdbx");
  });

  it("ne réutilise pas le fichier clé d’un autre coffre", async () => {
    await renderChoose();
    dialog.open
      .mockResolvedValueOnce("/tmp/a.kdbx")
      .mockResolvedValueOnce("/tmp/b.kdbx");
    api.keyfileForVault.mockImplementation(async (vault: string) =>
      vault === "/tmp/a.kdbx" ? "/tmp/a.key" : null,
    );

    await fireEvent.click(
      screen.getByRole("button", { name: /Ouvrir un coffre/ }),
    );
    await screen.findByRole("heading", {
      name: "Déverrouillez votre coffre",
    });
    await screen.findByText("a.key");

    await fireEvent.click(screen.getByRole("button", { name: /Changer/ }));
    await screen.findByText("/tmp/b.kdbx");
    await waitFor(() =>
      expect(api.keyfileForVault).toHaveBeenCalledWith("/tmp/b.kdbx"),
    );
    expect(screen.queryByText("a.key")).not.toBeInTheDocument();
    expect(screen.getByText("Aucun fichier clé")).toBeInTheDocument();
    expect(dialog.open).toHaveBeenLastCalledWith(
      expect.objectContaining({ defaultPath: "/tmp/a.kdbx" }),
    );
  });

  it("génère et utilise un fichier clé seul à la création", async () => {
    dialog.save
      .mockResolvedValueOnce("/tmp/nouveau.kdbx")
      .mockResolvedValueOnce("/tmp/nouveau.key");
    const onUnlocked = await openCreate();

    await fireEvent.click(
      screen.getByRole("button", { name: /Générer un fichier clé/ }),
    );
    await waitFor(() =>
      expect(api.keyfileGenerate).toHaveBeenCalledWith("/tmp/nouveau.key"),
    );
    await waitFor(() =>
      expect(api.keyfileCheck).toHaveBeenCalledWith("/tmp/nouveau.key"),
    );
    await screen.findByText("nouveau.key");

    await fireEvent.click(
      screen.getByRole("button", { name: /Créer et ouvrir/ }),
    );
    await waitFor(() =>
      expect(api.vaultCreate).toHaveBeenCalledWith(
        "/tmp/nouveau.kdbx",
        "",
        "/tmp/nouveau.key",
      ),
    );
    expect(onUnlocked).toHaveBeenCalledTimes(1);
  });
});

describe("LockScreen — focus et état busy", () => {
  it("focus le mot de passe et réinitialise les secrets au retour", async () => {
    await openCreate();
    const input = screen.getByLabelText(/Mot de passe maître/);
    await waitFor(() => expect(input).toHaveFocus());

    await fireEvent.input(input, { target: { value: "secret" } });
    await fireEvent.input(screen.getByLabelText(/Confirmation/), {
      target: { value: "secret" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: "Afficher le mot de passe" }),
    );
    expect(input).toHaveAttribute("type", "text");

    await fireEvent.click(screen.getByRole("button", { name: /Retour/ }));
    expect(
      screen.getByRole("heading", { name: "Bienvenue dans Crypte" }),
    ).toBeInTheDocument();

    await fireEvent.click(
      screen.getByRole("button", { name: /Créer un coffre/ }),
    );
    await screen.findByRole("heading", { name: "Créez votre coffre" });
    const newInput = screen.getByLabelText(/Mot de passe maître/);
    expect(newInput).toHaveValue("");
    expect(newInput).toHaveAttribute("type", "password");
    expect(screen.getByLabelText(/Confirmation/)).toHaveValue("");
  });

  it("désactive le submit pendant l’ouverture puis appelle onUnlocked", async () => {
    let finishOpen!: () => void;
    api.lastVaultPath.mockResolvedValue("/tmp/existant.kdbx");
    api.vaultOpen.mockImplementation(
      () =>
        new Promise<void>((resolve) => {
          finishOpen = resolve;
        }),
    );
    const onUnlocked = renderScreen();
    await screen.findByRole("heading", {
      name: "Déverrouillez votre coffre",
    });
    await waitFor(() =>
      expect(api.keyfileForVault).toHaveBeenCalledWith("/tmp/existant.kdbx"),
    );

    await fireEvent.input(screen.getByLabelText(/Mot de passe maître/), {
      target: { value: "master" },
    });
    const submit = screen.getByRole("button", { name: /Déverrouiller/ });
    await fireEvent.click(submit);
    await waitFor(() => expect(submit).toBeDisabled());
    expect(submit).toHaveTextContent("…");
    expect(onUnlocked).not.toHaveBeenCalled();

    finishOpen();
    await waitFor(() => expect(onUnlocked).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(submit).not.toBeDisabled());
  });

  it("refuse le double submit et ignore la réponse après destruction", async () => {
    const pending = deferred<void>();
    api.lastVaultPath.mockResolvedValue("/tmp/existant.kdbx");
    api.vaultOpen.mockReturnValueOnce(pending.promise);
    const onUnlocked = vi.fn();
    const view = render(LockScreen, { props: { onUnlocked } });
    const input = await screen.findByLabelText(/Mot de passe maître/);
    await fireEvent.input(input, { target: { value: "master" } });
    const form = document.querySelector("form.lock-form");
    expect(form).not.toBeNull();

    void fireEvent.submit(form!);
    void fireEvent.submit(form!);
    await waitFor(() => expect(api.vaultOpen).toHaveBeenCalledTimes(1));
    view.unmount();
    pending.resolve();
    await new Promise((resolve) => setTimeout(resolve, 20));

    expect(api.vaultOpen).toHaveBeenCalledTimes(1);
    expect(onUnlocked).not.toHaveBeenCalled();
    expect(localStorage.getItem(LAST_VAULT_KEY)).toBeNull();
  });
});
