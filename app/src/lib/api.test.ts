import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import {
  entriesList,
  passwordStrength,
  vaultCreate,
  vaultRekey,
} from "#lib/api.ts";
import { ApiError, asApiError, errorMessage } from "#lib/errors.ts";

describe("contrat API Tauri", () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it("transmet les noms de commandes et les arguments camelCase", async () => {
    invoke.mockResolvedValue({ path: "/tmp/coffre.kdbx" });
    await vaultRekey("master", null, false);
    expect(invoke).toHaveBeenCalledWith("vault_rekey", {
      password: "master",
      keyfile: null,
      deleteSnapshots: false,
    });

    invoke.mockResolvedValue([]);
    await expect(entriesList()).resolves.toEqual([]);
    expect(invoke).toHaveBeenCalledWith("entries_list", undefined);
  });

  it("transmet le secret à password_strength via call()", async () => {
    const password = "a".repeat(20);
    const strength = { score: 1, bits: 37.603_517_745_128_734 };
    invoke.mockResolvedValue(strength);

    await expect(passwordStrength(password)).resolves.toEqual(strength);
    expect(invoke).toHaveBeenCalledWith("password_strength", { password });
  });

  it("normalise une erreur structurale Tauri en ApiError", async () => {
    invoke.mockRejectedValue({
      code: "already_exists",
      message: "le fichier existe déjà",
    });
    const error = await vaultCreate("/tmp/coffre.kdbx", "master").catch(
      (caught: unknown) => caught,
    );
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({
      code: "already_exists",
      message: "le fichier existe déjà",
    });
  });

  it("garde les anciennes erreurs et les messages inconnus lisibles", () => {
    expect(errorMessage(new Error("panne")) === "panne").toBe(true);
    expect(asApiError("ancienne erreur").message).toBe("ancienne erreur");
    expect(asApiError({ code: "future_code", message: "reste lisible" })).toMatchObject({
      code: "internal",
      message: "reste lisible",
    });
  });
});
