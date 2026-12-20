import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import EntryList from "./EntryList.svelte";
import type { EntryInfo } from "#lib/types.ts";

const entries: EntryInfo[] = [
  {
    uuid: "u1",
    title: "GitHub",
    username: "alice",
    url: "https://github.com",
    group: "Internet",
    tags: ["dev"],
    favorite: true,
    has_totp: true,
  },
  {
    uuid: "u2",
    title: "Banque",
    username: null,
    url: null,
    group: "Finance",
    tags: ["argent"],
    favorite: false,
    has_totp: false,
  },
];

describe("EntryList", () => {
  it("affiche favoris, TOTP et tags puis sélectionne une entrée", async () => {
    const onselect = vi.fn();
    const { container } = render(EntryList, {
      props: { entries, selected: null, onselect },
    });

    expect(screen.getByText("GitHub")).toBeInTheDocument();
    expect(screen.getByText("TOTP activé")).toBeInTheDocument();
    expect(container.querySelectorAll(".entry-flags .entry-flag--fav")).toHaveLength(1);
    expect(container.querySelectorAll(".entry-flag--warn")).toHaveLength(0);

    const buttons = screen.getAllByRole("button");
    expect(buttons).toHaveLength(2);
    await fireEvent.click(buttons[0]);
    expect(onselect).toHaveBeenCalledWith("u1");
  });

  it("signale les entrées à vérifier", () => {
    const { container } = render(EntryList, {
      props: {
        entries,
        selected: null,
        onselect: vi.fn(),
        reviewIds: new Set(["u2"]),
      },
    });
    expect(container.querySelectorAll(".entry-flag--warn")).toHaveLength(1);
    expect(screen.getByText("À vérifier")).toBeInTheDocument();
  });

  it("affiche l'état vide", () => {
    const { container } = render(EntryList, {
      props: { entries: [], selected: null, onselect: vi.fn() },
    });
    expect(container.querySelectorAll(".entry-item")).toHaveLength(0);
    expect(container.querySelectorAll(".empty-state")).toHaveLength(0);
  });
});
