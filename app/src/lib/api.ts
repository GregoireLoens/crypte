// Enveloppes typées autour de `invoke` (commandes Tauri).

import { invoke } from "@tauri-apps/api/core";
import type {
  AuditReport,
  BackupInfo,
  EntryDetails,
  EntryDraft,
  EntryInfo,
  GroupInfo,
  ImportReport,
  PairingInfo,
  PasswordOptions,
  Settings,
  TotpStatus,
  VaultStatus,
} from "./types";

/** Chemin du dernier coffre ouvert (persisté côté backend), ou `null`. */
export const lastVaultPath = () => invoke<string | null>("last_vault_path");

/** Fichier clé mémorisé pour un coffre donné (ou `null`). */
export const keyfileForVault = (vault: string) =>
  invoke<string | null>("keyfile_for_vault", { vault });

/** Vérifie qu'un fichier clé est lisible (rejette sinon). */
export const keyfileCheck = (path: string) =>
  invoke<void>("keyfile_check", { path });

/** Génère un fichier clé aléatoire (32 octets, format KeePass). */
export const keyfileGenerate = (path: string) =>
  invoke<void>("keyfile_generate", { path });

/** `keyfile` : `null`/absent = coffre protégé par mot de passe seul. */
export const vaultCreate = (
  path: string,
  password: string,
  keyfile: string | null = null,
) => invoke<VaultStatus>("vault_create", { path, password, keyfile });

export const vaultOpen = (
  path: string,
  password: string,
  keyfile: string | null = null,
) => invoke<VaultStatus>("vault_open", { path, password, keyfile });

export const vaultLock = () => invoke<void>("vault_lock");

export const vaultSave = () => invoke<VaultStatus>("vault_save");

export const vaultStatus = () =>
  invoke<VaultStatus | null>("vault_status");

export const vaultRekey = (
  password: string,
  keyfile: string | null = null,
  deleteSnapshots = true,
) =>
  invoke<VaultStatus>("vault_rekey", {
    password,
    keyfile,
    deleteSnapshots,
  });

export const vaultRestoreBackup = () =>
  invoke<VaultStatus>("vault_restore_backup");

/** Crée un instantané `.bak` horodaté (enregistre d'abord si nécessaire). */
export const vaultBackupCreate = () =>
  invoke<BackupInfo>("vault_backup_create");

/** Liste les instantanés `.bak` horodatés, du plus récent au plus ancien. */
export const vaultBackupList = () =>
  invoke<BackupInfo[]>("vault_backup_list");

/** Restaure un instantané `.bak` horodaté par son nom. */
export const vaultBackupRestore = (name: string) =>
  invoke<VaultStatus>("vault_backup_restore", { name });

/** Supprime un instantané `.bak` horodaté et retourne la liste restante. */
export const vaultBackupDelete = (name: string) =>
  invoke<BackupInfo[]>("vault_backup_delete", { name });

export const vaultAudit = () => invoke<AuditReport>("vault_audit");

export const vaultExport = (path: string, format: "json" | "csv") =>
  invoke<number>("vault_export", { path, format });

export const vaultImport = (path: string, format: "json" | "csv") =>
  invoke<ImportReport>("vault_import", { path, format });

export const entriesList = () => invoke<EntryInfo[]>("entries_list");

export const entriesSearch = (query: string) =>
  invoke<EntryInfo[]>("entries_search", { query });

export const entryGet = (uuid: string) =>
  invoke<EntryDetails>("entry_get", { uuid });

export const entryAdd = (group: string, draft: EntryDraft) =>
  invoke<string>("entry_add", { group, draft });

export const entryUpdate = (uuid: string, draft: EntryDraft) =>
  invoke<void>("entry_update", { uuid, draft });

export const entryMove = (uuid: string, group: string) =>
  invoke<void>("entry_move", { uuid, group });

export const entryDelete = (uuid: string) =>
  invoke<void>("entry_delete", { uuid });

export const entryTotp = (uuid: string) =>
  invoke<TotpStatus>("entry_totp", { uuid });

export const entryRestoreHistory = (uuid: string, index: number) =>
  invoke<EntryDetails>("entry_restore_history", { uuid, index });

export const entryAttachmentAdd = (
  uuid: string,
  name: string,
  sourcePath: string,
) => invoke<EntryDetails>("entry_attachment_add", { uuid, name, sourcePath });

export const entryAttachmentExport = (
  uuid: string,
  name: string,
  targetPath: string,
) =>
  invoke<void>("entry_attachment_export", { uuid, name, targetPath });

export const entryAttachmentRemove = (uuid: string, name: string) =>
  invoke<EntryDetails>("entry_attachment_remove", { uuid, name });

export const groupsList = () => invoke<GroupInfo[]>("groups_list");

export const groupCreate = (path: string) =>
  invoke<void>("group_create", { path });

export const groupRename = (path: string, name: string) =>
  invoke<void>("group_rename", { path, name });

export const groupDelete = (path: string) =>
  invoke<void>("group_delete", { path });

export const generatePassword = (options: PasswordOptions) =>
  invoke<string>("generate", { options });

export const settingsGet = () => invoke<Settings>("settings_get");

export const settingsUpdate = (settings: Settings) =>
  invoke<Settings>("settings_update", { settings });

/** Extensions navigateur appairées (sans jeton). */
export const browserPairingsList = () =>
  invoke<PairingInfo[]>("browser_pairings_list");

/** Révoque l'appairage d'une extension. */
export const browserPairingRevoke = (extensionId: string) =>
  invoke<PairingInfo[]>("browser_pairing_revoke", {
    extensionId,
  });

/** Répond à une demande d'appairage (Autoriser / Refuser). */
export const browserPairRespond = (requestId: string, allow: boolean) =>
  invoke<void>("browser_pair_respond", { requestId, allow });
