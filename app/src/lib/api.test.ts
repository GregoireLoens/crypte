import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import { entriesList, vaultCreate, vaultRekey } from "./api";
import { ApiError, asApiError, errorMessage } from "./errors";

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
