import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import GeneratorView from "./GeneratorView.svelte";
import type { EntryInfo } from "$lib/types";

const api = vi.hoisted(() => ({
  generatePassword: vi.fn(),
  entryGet: vi.fn(),
  entryUpdate: vi.fn(),
}));

const clipboard = vi.hoisted(() => ({
  copyWithAutoClear: vi.fn(),
  clipboardClearSeconds: vi.fn(() => 20),
}));

vi.mock("$lib/api", () => api);
vi.mock("$lib/clipboard", () => clipboard);

const entries: EntryInfo[] = [
  {
    uuid: "u1",
    title: "GitHub",
    username: "alice",
    url: "https://github.com",
    group: "Internet",
    tags: [],
    favorite: false,
    has_totp: false,
  },
];

describe("GeneratorView", () => {
  beforeEach(() => {
    for (const fn of Object.values(api)) fn.mockReset();
    clipboard.copyWithAutoClear.mockReset().mockResolvedValue(undefined);
    api.generatePassword.mockResolvedValue("Gen3rated-Passw0rd!");
    api.entryGet.mockResolvedValue({
      info: entries[0],
      password: "ancien",
      notes: "note",
      custom_fields: [],
      otp: null,
      attachments: [],
      history: [],
    });
    api.entryUpdate.mockResolvedValue(undefined);
  });

  it("génère, affiche la force et copie le mot de passe", async () => {
    const onnotify = vi.fn();
    const { container } = render(GeneratorView, {
      props: { entries, onnotify, onapplied: vi.fn() },
    });
    await waitFor(() =>
      expect(container.querySelector(".gen-value")).toHaveTextContent(
        "Gen3rated-Passw0rd!",
      ),
    );
    expect(api.generatePassword).toHaveBeenCalledWith(
      expect.objectContaining({
        length: 20,
        lower: true,
        upper: true,
        digits: true,
        symbols: true,
        avoid_ambiguous: true,
      }),
    );
    expect(screen.getByText(/bits d’entropie/)).toBeInTheDocument();

    await fireEvent.click(screen.getByRole("button", { name: /Copier/i }));
    expect(clipboard.copyWithAutoClear).toHaveBeenCalledWith(
      "Gen3rated-Passw0rd!",
    );
    expect(onnotify).toHaveBeenCalledWith(
      expect.stringContaining("effacement dans 20 s"),
      expect.any(Object),
    );
  });

  it("régénère quand la longueur change et applique à une entrée", async () => {
    const onapplied = vi.fn();
    const onnotify = vi.fn();
    render(GeneratorView, {
      props: { entries, onnotify, onapplied },
    });
    await waitFor(() => expect(api.generatePassword).toHaveBeenCalled());
    api.generatePassword.mockClear();
    await fireEvent.input(screen.getByLabelText("Longueur"), {
      target: { value: "32" },
    });
    await waitFor(() =>
      expect(api.generatePassword).toHaveBeenLastCalledWith(
        expect.objectContaining({ length: 32 }),
      ),
    );

    await fireEvent.change(screen.getByLabelText(/Entrée à mettre à jour/i), {
      target: { value: "u1" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: /Appliquer/i }),
    );
    await waitFor(() => expect(api.entryUpdate).toHaveBeenCalled());
    expect(api.entryUpdate.mock.calls[0][1]).toMatchObject({
      title: "GitHub",
      password: "Gen3rated-Passw0rd!",
      notes: "note",
    });
    expect(onapplied).toHaveBeenCalledWith("u1");
  });

  it("préremplit l'entrée cible via initialTarget", async () => {
    render(GeneratorView, {
      props: {
        entries,
        onnotify: vi.fn(),
        onapplied: vi.fn(),
        initialTarget: "u1",
      },
    });
    await waitFor(() =>
      expect(screen.getByLabelText(/Entrée à mettre à jour/i)).toHaveValue("u1"),
    );
  });
});
