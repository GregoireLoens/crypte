import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import CommandPalette from "./CommandPalette.svelte";
import type { EntryInfo } from "#lib/types.ts";

const entries: EntryInfo[] = [
  {
    uuid: "u1",
    title: "GitHub",
    username: "alice",
    url: "https://github.com",
    group: "Internet",
    tags: [],
    favorite: true,
    has_totp: false,
  },
  {
    uuid: "u2",
    title: "Banque",
    username: "bob",
    url: "https://banque.example",
    group: "Finance",
    tags: [],
    favorite: false,
    has_totp: false,
  },
];

function renderPalette() {
  const onselectentry = vi.fn();
  const onaction = vi.fn();
  const onclose = vi.fn();
  const utils = render(CommandPalette, {
    props: { entries, onselectentry, onaction, onclose },
  });
  return { ...utils, onselectentry, onaction, onclose };
}

describe("CommandPalette", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("affiche les actions et les entrées, filtre et navigue au clavier", async () => {
    const { onselectentry, onclose } = renderPalette();
    const dialog = screen.getByRole("dialog", {
      name: "Palette de commandes",
    });
    expect(dialog).toBeInTheDocument();
    expect(screen.getByText("Nouvelle entrée")).toBeInTheDocument();
    expect(screen.getByText("GitHub")).toBeInTheDocument();

    const input = screen.getByLabelText(/Rechercher une entrée ou une action/i);
    await fireEvent.input(input, { target: { value: "banque" } });
    expect(screen.queryByText("GitHub")).not.toBeInTheDocument();
    expect(screen.getByText("Banque")).toBeInTheDocument();

    await fireEvent.keyDown(input, { key: "Enter" });
    expect(onselectentry).toHaveBeenCalledWith("u2");
    expect(onclose).toHaveBeenCalled();
  });

  it("déclenche une action au clic", async () => {
    const { onaction, onclose } = renderPalette();
    await fireEvent.click(
      screen.getByRole("option", { name: /Générateur de mots de passe/i }),
    );
    expect(onaction).toHaveBeenCalledWith("generator");
    expect(onclose).toHaveBeenCalled();
  });

  it("affiche un état vide", async () => {
    const { onaction } = renderPalette();
    const input = screen.getByLabelText(/Rechercher une entrée ou une action/i);
    await fireEvent.input(input, { target: { value: "introuvable-xyz" } });
    expect(screen.getByText(/Aucun résultat/i)).toBeInTheDocument();
    expect(onaction).not.toHaveBeenCalled();
  });
});
