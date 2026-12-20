import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import EntryEditor from "./EntryEditor.svelte";

const api = vi.hoisted(() => ({ generatePassword: vi.fn() }));
const clipboard = vi.hoisted(() => ({ copyWithAutoClear: vi.fn() }));

vi.mock("#lib/api.ts", () => api);
vi.mock("#lib/clipboard.ts", () => clipboard);

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

describe("EntryEditor", () => {
  beforeEach(() => {
    api.generatePassword.mockReset().mockResolvedValue("Gen3rated-Passw0rd!");
    clipboard.copyWithAutoClear.mockReset().mockResolvedValue(undefined);
  });

  it("émet un draft complet avec tags, champs personnalisés, OTP et favori", async () => {
    const onSave = vi.fn().mockResolvedValue(undefined);
    const onClose = vi.fn();
    const { container } = render(EntryEditor, {
      props: {
        title: "Nouvelle entrée",
        initial: { title: "" },
        onSave,
        onClose,
      },
    });

    await fireEvent.input(screen.getByLabelText(/Nom de l’entrée/i), {
      target: { value: "GitHub" },
    });
    await fireEvent.input(screen.getByLabelText(/^Identifiant$/i), {
      target: { value: "alice" },
    });
    await fireEvent.input(screen.getByLabelText(/^Mot de passe$/i), {
      target: { value: "s3cr3t!" },
    });
    await fireEvent.input(screen.getByLabelText(/^Site web$/i), {
      target: { value: "https://github.com" },
    });
    await fireEvent.input(screen.getByLabelText(/^Tags$/i), {
      target: { value: "dev, pro, , dev" },
    });
    await fireEvent.input(screen.getByLabelText(/TOTP/i), {
      target: {
        value:
          "otpauth://totp/Crypte:alice?secret=GEZDGNBVGY3TQOJQ&period=30&digits=6",
      },
    });
    await fireEvent.input(screen.getByLabelText(/^Notes$/i), {
      target: { value: "note" },
    });

    await fireEvent.click(
      screen.getByRole("button", { name: /Ajouter un champ/i }),
    );
    await fireEvent.input(
      screen.getByLabelText("Nom du champ personnalisé"),
      { target: { value: "Compte" } },
    );
    await fireEvent.input(
      screen.getByLabelText("Valeur du champ personnalisé"),
      { target: { value: "perso" } },
    );
    await fireEvent.click(screen.getByLabelText(/Ajouter aux favoris/i));

    const form = container.querySelector("form");
    expect(form).not.toBeNull();
    await fireEvent.submit(form!);

    expect(onSave).toHaveBeenCalledTimes(1);
    const [group, draft] = onSave.mock.calls[0];
    expect(group).toBe("");
    expect(draft).toMatchObject({
      title: "GitHub",
      username: "alice",
      password: "s3cr3t!",
      url: "https://github.com",
      notes: "note",
      tags: ["dev", "pro", "dev"],
      custom_fields: [{ name: "Compte", value: "perso", protected: false }],
      favorite: true,
    });
    expect(draft.otp).toContain("otpauth://totp/");
  });

  it("refuse un titre vide sans appeler onSave", async () => {
    const onSave = vi.fn();
    const { container } = render(EntryEditor, {
      props: {
        title: "Nouvelle entrée",
        initial: { title: "" },
        onSave,
        onClose: vi.fn(),
      },
    });
    await fireEvent.submit(container.querySelector("form")!);
    expect(onSave).not.toHaveBeenCalled();
    expect(screen.getByRole("alert")).toHaveTextContent(/titre est requis/i);
  });

  it("ignore une génération résolue après une plus récente", async () => {
    const first = deferred<string>();
    const second = deferred<string>();
    api.generatePassword
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    render(EntryEditor, {
      props: {
        title: "Nouvelle entrée",
        initial: { title: "GitHub" },
        onSave: vi.fn(),
        onClose: vi.fn(),
      },
    });
    await fireEvent.click(screen.getByTitle("Générateur de mots de passe"));
    const generate = screen.getByRole("button", { name: "Générer" });
    await fireEvent.click(generate);
    await waitFor(() => expect(api.generatePassword).toHaveBeenCalledTimes(1));
    await fireEvent.click(generate);
    await waitFor(() => expect(api.generatePassword).toHaveBeenCalledTimes(2));

    second.resolve("Nouveau-secret");
    expect(await screen.findByText("Nouveau-secret")).toBeInTheDocument();
    first.resolve("Ancien-secret");
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(screen.getByText("Nouveau-secret")).toBeInTheDocument();
    expect(screen.queryByText("Ancien-secret")).not.toBeInTheDocument();
  });
});
