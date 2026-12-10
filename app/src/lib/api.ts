// Enveloppes typées autour de `invoke` (commandes Tauri).

import { invoke } from "@tauri-apps/api/core";
import type {
  EntryDetails,
  EntryDraft,
  EntryInfo,
  GroupInfo,
  PasswordOptions,
  VaultStatus,
} from "./types";

/** Chemin du dernier coffre ouvert (persisté côté backend), ou `null`. */
export const lastVaultPath = () => invoke<string | null>("last_vault_path");

export const vaultCreate = (path: string, password: string) =>
  invoke<VaultStatus>("vault_create", { path, password });

export const vaultOpen = (path: string, password: string) =>
  invoke<VaultStatus>("vault_open", { path, password });

export const vaultLock = () => invoke<void>("vault_lock");

export const vaultSave = () => invoke<VaultStatus>("vault_save");

export const vaultStatus = () =>
  invoke<VaultStatus | null>("vault_status");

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

export const groupsList = () => invoke<GroupInfo[]>("groups_list");

export const groupCreate = (path: string) =>
  invoke<void>("group_create", { path });

export const groupRename = (path: string, name: string) =>
  invoke<void>("group_rename", { path, name });

export const groupDelete = (path: string) =>
  invoke<void>("group_delete", { path });

export const generatePassword = (options: PasswordOptions) =>
  invoke<string>("generate", { options });