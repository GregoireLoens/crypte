// Types miroirs des structures sérialisées de crypte-core / crypte-app.

export interface EntryInfo {
  uuid: string;
  title: string;
  username: string | null;
  url: string | null;
  group: string;
}

export interface EntryDetails {
  info: EntryInfo;
  password: string | null;
  notes: string | null;
}

export interface EntryDraft {
  title: string;
  username?: string | null;
  password?: string | null;
  url?: string | null;
  notes?: string | null;
}

export interface GroupInfo {
  name: string;
  path: string;
  depth: number;
  entries: number;
  total_entries: number;
}

export interface VaultStatus {
  path: string;
  dirty: boolean;
  /** Fichier clé utilisé pour ce coffre (`null` si mot de passe seul). */
  keyfile: string | null;
}

export interface PasswordOptions {
  length: number;
  lower: boolean;
  upper: boolean;
  digits: boolean;
  symbols: boolean;
}