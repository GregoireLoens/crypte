import type {
  AuditState,
  Settings,
  VaultStatus,
} from "#lib/types.ts";

export type ThemeScheme = "calcaire" | "encre";
export type TransferFormat = "json" | "csv";

export interface SettingsViewProps {
  settings: Settings;
  vaultStatus: VaultStatus | null;
  auditState: AuditState;
  onsettingsupdated: (settings: Settings) => void;
  onvaultchanged: () => Promise<void> | void;
  onlocknow: () => void;
  onviewreview: () => void;
  onauditretry: () => void;
}
