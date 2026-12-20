export type PasswordStrengthTone = "ok" | "warn" | "danger";

export interface PasswordStrengthPresentation {
  label: string;
  tone: PasswordStrengthTone;
  icon: string;
}

/** Traduit uniquement le score du cœur en éléments de présentation. */
export function describePasswordStrength(
  score: number,
): PasswordStrengthPresentation {
  if (score === 4) {
    return { label: "Fort", tone: "ok", icon: "verified_user" };
  }
  if (score === 3) {
    return { label: "Solide", tone: "ok", icon: "check_circle" };
  }
  if (score === 2) {
    return { label: "Moyen", tone: "warn", icon: "warning" };
  }
  return { label: "Faible", tone: "danger", icon: "error" };
}
