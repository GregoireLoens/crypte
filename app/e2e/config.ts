import { isAbsolute } from "node:path";

function requiredEnv(name: string): string {
  const value = process.env[name];
  if (!value) {
    throw new Error(
      `Variable ${name} absente : lancez le harnais via scripts/test-e2e.sh.`,
    );
  }
  return value;
}

function requiredAbsoluteEnv(name: string): string {
  const value = requiredEnv(name);
  if (!isAbsolute(value)) {
    throw new Error(`Variable ${name} : un chemin absolu est requis.`);
  }
  return value;
}

// Toutes les valeurs secrètes sont des fixtures synthétiques fournies par le
// script. Aucun repli vers un mot de passe réel ou persistant n'est autorisé.
export const e2eConfig = {
  appBinary: requiredAbsoluteEnv("CRYPTE_E2E_APP_BINARY"),
  runDir: requiredAbsoluteEnv("CRYPTE_E2E_RUN_DIR"),
  templateVault: requiredAbsoluteEnv("CRYPTE_E2E_TEMPLATE_VAULT"),
  tauriDriver: requiredAbsoluteEnv("CRYPTE_E2E_TAURI_DRIVER"),
  webkitDriver: requiredAbsoluteEnv("CRYPTE_E2E_WEBKIT_DRIVER"),
  masterPassword: requiredEnv("CRYPTE_E2E_MASTER_PASSWORD"),
  wrongPassword: requiredEnv("CRYPTE_E2E_WRONG_PASSWORD"),
  entryPassword: requiredEnv("CRYPTE_E2E_ENTRY_PASSWORD"),
  secondEntryPassword: requiredEnv("CRYPTE_E2E_SECOND_ENTRY_PASSWORD"),
} as const;

export const fixture = {
  vaultName: "e2e.kdbx",
  firstTitle: "Exemple E2E",
  firstUsername: "e2e-alice",
  firstNotes: "Note principale E2E",
  secondTitle: "Second exemple E2E",
  secondUsername: "e2e-bob",
  secondNotes: "Note secondaire E2E",
} as const;

// Utilisé uniquement pour des assertions booléennes : ne jamais journaliser
// cette liste ni le contenu du DOM qui pourrait la contenir.
export const fixtureSecrets = [
  e2eConfig.masterPassword,
  e2eConfig.wrongPassword,
  e2eConfig.entryPassword,
  e2eConfig.secondEntryPassword,
] as const;
