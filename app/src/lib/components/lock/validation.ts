export type LockMode = "choose" | "open" | "create";

export interface CredentialsValidationInput {
  mode: LockMode;
  password: string;
  confirm: string;
  keyfile: string;
}

/**
 * Valide les facteurs sans effectuer d'appel backend ni modifier d'état.
 * Un fichier clé non vide (après suppression des espaces) suffit à lui seul.
 */
export function validateCredentials({
  mode,
  password,
  confirm,
  keyfile,
}: CredentialsValidationInput): string | null {
  const usesKeyfile = keyfile.trim() !== "";
  // Les deux facteurs sont facultatifs individuellement, mais il en faut un.
  if (!password && !usesKeyfile) {
    return "Mot de passe maître ou fichier clé requis.";
  }
  if (mode === "create" && password !== confirm) {
    return "Les mots de passe ne correspondent pas.";
  }
  return null;
}
