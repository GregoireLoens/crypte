import { describe, expect, it } from "vitest";
import { describePasswordStrength } from "#lib/password.ts";

describe("présentation de la robustesse", () => {
  it.each([
    [0, "Faible", "danger", "error"],
    [1, "Faible", "danger", "error"],
    [2, "Moyen", "warn", "warning"],
    [3, "Solide", "ok", "check_circle"],
    [4, "Fort", "ok", "verified_user"],
  ])("mappe le score %i sans recalculer la robustesse", (score, label, tone, icon) => {
    expect(describePasswordStrength(score)).toEqual({ label, tone, icon });
  });
});
