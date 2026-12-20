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
  beforeEach(() => {
    for (const fn of Object.values(api)) fn.mockReset();
    dialog.open.mockReset();
    dialog.save.mockReset().mockResolvedValue("/tmp/nouveau.kdbx");
    api.lastVaultPath.mockResolvedValue(null);
    api.keyfileForVault.mockResolvedValue(null);
    localStorage.clear();
  });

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
});
