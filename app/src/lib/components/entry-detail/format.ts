import type { CustomField } from "#lib/types.ts";
import type { CopiedState } from "./types.ts";

export function fieldValue(field: CustomField, revealed: boolean): string {
  if (field.protected && !revealed) {
    return "•".repeat(Math.min(field.value.length, 24)) || "—";
  }
  return field.value || "—";
}

export function formatCopiedMessage(copied: CopiedState): string {
  return copied === "pw"
    ? "Mot de passe copié dans le presse-papiers."
    : copied === "user"
      ? "Identifiant copié dans le presse-papiers."
      : copied === "url"
        ? "URL copiée dans le presse-papiers."
        : copied === "otp"
          ? "Code TOTP copié dans le presse-papiers."
          : copied === "custom"
            ? "Valeur du champ copiée dans le presse-papiers."
            : "";
}
