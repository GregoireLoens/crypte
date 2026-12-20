import { describe, expect, it } from "vitest";
import { validateCredentials } from "./validation.ts";

describe("validateCredentials", () => {
  it("exige au moins un facteur", () => {
    expect(
      validateCredentials({
        mode: "open",
        password: "",
        confirm: "",
        keyfile: "",
      }),
    ).toBe("Mot de passe maître ou fichier clé requis.");
    expect(
      validateCredentials({
        mode: "create",
        password: "",
        confirm: "",
        keyfile: "   ",
      }),
    ).toBe("Mot de passe maître ou fichier clé requis.");
  });

  it("accepte un fichier clé seul, y compris à la création", () => {
    expect(
      validateCredentials({
        mode: "open",
        password: "",
        confirm: "",
        keyfile: "/tmp/coffre.key",
      }),
    ).toBeNull();
    expect(
      validateCredentials({
        mode: "create",
        password: "",
        confirm: "",
        keyfile: "/tmp/coffre.key",
      }),
    ).toBeNull();
  });

  it("vérifie la confirmation uniquement à la création", () => {
    expect(
      validateCredentials({
        mode: "create",
        password: "master",
        confirm: "autre",
        keyfile: "",
      }),
    ).toBe("Les mots de passe ne correspondent pas.");
    expect(
      validateCredentials({
        mode: "open",
        password: "master",
        confirm: "autre",
        keyfile: "",
      }),
    ).toBeNull();
  });

  it("accepte la composition mot de passe et fichier clé", () => {
    expect(
      validateCredentials({
        mode: "create",
        password: "master",
        confirm: "master",
        keyfile: "/tmp/coffre.key",
      }),
    ).toBeNull();
  });
});
