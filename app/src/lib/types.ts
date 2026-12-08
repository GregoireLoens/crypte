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

export interface VaultStatus {
  path: string;
  dirty: boolean;
}

export interface PasswordOptions {
  length: number;
  lower: boolean;
  upper: boolean;
  digits: boolean;
  symbols: boolean;
}