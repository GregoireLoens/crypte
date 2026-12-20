// Types miroirs des structures sérialisées de crypte-core / crypte-app.

export interface CustomField {
  name: string;
  value: string;
  protected: boolean;
}

export interface AttachmentInfo {
  name: string;
  size: number;
  protected: boolean;
}

export interface HistoryItem {
  index: number;
  title: string;
  username: string | null;
  url: string | null;
  notes: string | null;
  tags: string[];
  favorite: boolean;
}

export interface TotpStatus {
  code: string;
  valid_for: number;
  period: number;
  digits: number;
  issuer: string | null;
  label: string;
}

export interface EntryInfo {
  uuid: string;
  title: string;
  username: string | null;
  url: string | null;
  group: string;
  tags: string[];
  favorite: boolean;
  has_totp: boolean;
  /** Dernière modification (timestamp Unix en secondes). */
  last_modified?: number | null;
}

export interface EntryDetails {
  info: EntryInfo;
  password: string | null;
  notes: string | null;
  custom_fields: CustomField[];
  otp: string | null;
  attachments: AttachmentInfo[];
  history: HistoryItem[];
}

export interface EntryDraft {
  title: string;
  username?: string | null;
  password?: string | null;
  url?: string | null;
  notes?: string | null;
  tags?: string[] | null;
  custom_fields?: CustomField[] | null;
  otp?: string | null;
  favorite?: boolean | null;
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
  backup_available: boolean;
}

/** Instantané `.bak` horodaté (copie chiffrée, aucun secret en clair). */
export interface BackupInfo {
  name: string;
  size_bytes: number;
  /** Dernière modification (timestamp Unix en secondes). */
  created_at: number;
}

export interface PasswordOptions {
  length: number;
  lower: boolean;
  upper: boolean;
  digits: boolean;
  symbols: boolean;
  avoid_ambiguous: boolean;
}

/** Résultat calculé par le cœur Rust, sans label ni algorithme côté UI. */
export interface PasswordStrength {
  /** Score de 0 (vide) à 4 (fort). */
  score: number;
  /** Estimation d’entropie en bits renvoyée par le cœur. */
  bits: number;
}

export interface Settings {
  clipboard_clear_seconds: number;
  auto_lock_minutes: number;
  clear_clipboard_on_lock: boolean;
}

export interface ImportReport {
  imported: number;
  skipped: number;
  errors: string[];
}

export interface AuditEntry {
  uuid: string;
  title: string;
  username: string | null;
  group: string;
  score: number;
  length: number;
}

export interface ReusedGroup {
  count: number;
  entries: AuditEntry[];
}

export interface AuditReport {
  total_entries: number;
  weak: AuditEntry[];
  reused: ReusedGroup[];
  old: AuditEntry[];
  without_totp: number;
}

export type AuditState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ready"; report: AuditReport }
  | { status: "error"; message: string };

export type CommandErrorCode =
  | "locked"
  | "invalid_input"
  | "invalid_uuid"
  | "not_found"
  | "already_exists"
  | "wrong_key"
  | "no_backup"
  | "io"
  | "internal";

export interface CommandError {
  code: CommandErrorCode;
  message: string;
}
