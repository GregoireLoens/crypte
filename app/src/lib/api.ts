// Enveloppes typées autour de `invoke` (commandes Tauri).

import { invoke } from "@tauri-apps/api/core";
import { asApiError } from "#lib/errors.ts";
import type {
  AuditReport,
  BackupInfo,
  EntryDetails,
  EntryDraft,
  EntryInfo,
  GroupInfo,
  ImportReport,
  PasswordOptions,
  PasswordStrength,
  Settings,
  TotpStatus,
  VaultStatus,
} from "#lib/types.ts";

/** Appelle une commande et normalise son erreur avant de la remettre à l’UI. */
async function call<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw asApiError(error);
  }
}

/** Chemin du dernier coffre ouvert (persisté côté backend), ou `null`. */
export const lastVaultPath = () => call<string | null>("last_vault_path");

/** Fichier clé mémorisé pour un coffre donné (ou `null`). */
export const keyfileForVault = (vault: string) =>
  call<string | null>("keyfile_for_vault", { vault });

/** Vérifie qu'un fichier clé est lisible (rejette sinon). */
export const keyfileCheck = (path: string) =>
  call<void>("keyfile_check", { path });

/** Génère un fichier clé aléatoire (32 octets, format KeePass). */
export const keyfileGenerate = (path: string) =>
  call<void>("keyfile_generate", { path });

/** `keyfile` : `null`/absent = coffre protégé par mot de passe seul. */
export const vaultCreate = (
  path: string,
  password: string,
  keyfile: string | null = null,
) => call<VaultStatus>("vault_create", { path, password, keyfile });

export const vaultOpen = (
  path: string,
  password: string,
  keyfile: string | null = null,
) => call<VaultStatus>("vault_open", { path, password, keyfile });

export const vaultLock = () => call<void>("vault_lock");

export const vaultSave = () => call<VaultStatus>("vault_save");

export const vaultStatus = () =>
  call<VaultStatus | null>("vault_status");

export const vaultRekey = (
  password: string,
  keyfile: string | null = null,
  deleteSnapshots = true,
) =>
  call<VaultStatus>("vault_rekey", {
    password,
    keyfile,
    deleteSnapshots,
  });

export const vaultRestoreBackup = () =>
  call<VaultStatus>("vault_restore_backup");

/** Crée un instantané `.bak` horodaté (enregistre d'abord si nécessaire). */
export const vaultBackupCreate = () =>
  call<BackupInfo>("vault_backup_create");

/** Liste les instantanés `.bak` horodatés, du plus récent au plus ancien. */
export const vaultBackupList = () =>
  call<BackupInfo[]>("vault_backup_list");

/** Restaure un instantané `.bak` horodaté par son nom. */
export const vaultBackupRestore = (name: string) =>
  call<VaultStatus>("vault_backup_restore", { name });

/** Supprime un instantané `.bak` horodaté et retourne la liste restante. */
export const vaultBackupDelete = (name: string) =>
  call<BackupInfo[]>("vault_backup_delete", { name });

export const vaultAudit = () => call<AuditReport>("vault_audit");

export const vaultExport = (path: string, format: "json" | "csv") =>
  call<number>("vault_export", { path, format });

export const vaultImport = (path: string, format: "json" | "csv") =>
  call<ImportReport>("vault_import", { path, format });

export const entriesList = () => call<EntryInfo[]>("entries_list");

export const entriesSearch = (query: string) =>
  call<EntryInfo[]>("entries_search", { query });

export const entryGet = (uuid: string) =>
  call<EntryDetails>("entry_get", { uuid });

export const entryAdd = (group: string, draft: EntryDraft) =>
  call<string>("entry_add", { group, draft });

export const entryUpdate = (uuid: string, draft: EntryDraft) =>
  call<void>("entry_update", { uuid, draft });

export const entryMove = (uuid: string, group: string) =>
  call<void>("entry_move", { uuid, group });

export const entryDelete = (uuid: string) =>
  call<void>("entry_delete", { uuid });

export const entryTotp = (uuid: string) =>
  call<TotpStatus>("entry_totp", { uuid });

export const entryRestoreHistory = (uuid: string, index: number) =>
  call<EntryDetails>("entry_restore_history", { uuid, index });

export const entryAttachmentAdd = (
  uuid: string,
  name: string,
  sourcePath: string,
) => call<EntryDetails>("entry_attachment_add", { uuid, name, sourcePath });

export const entryAttachmentExport = (
  uuid: string,
  name: string,
  targetPath: string,
) =>
  call<void>("entry_attachment_export", { uuid, name, targetPath });

export const entryAttachmentRemove = (uuid: string, name: string) =>
  call<EntryDetails>("entry_attachment_remove", { uuid, name });

export const groupsList = () => call<GroupInfo[]>("groups_list");

export const groupCreate = (path: string) =>
  call<void>("group_create", { path });

export const groupRename = (path: string, name: string) =>
  call<void>("group_rename", { path, name });

export const groupDelete = (path: string) =>
  call<void>("group_delete", { path });

export const generatePassword = (options: PasswordOptions) =>
  call<string>("generate", { options });

export const passwordStrength = (password: string) =>
  call<PasswordStrength>("password_strength", { password });

export const settingsGet = () => call<Settings>("settings_get");

export const settingsUpdate = (settings: Settings) =>
  call<Settings>("settings_update", { settings });
