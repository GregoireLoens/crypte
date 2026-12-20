import * as api from "#lib/api.ts";
import { errorMessage } from "#lib/errors.ts";
import type { BackupInfo } from "#lib/types.ts";

type VaultChanged = () => Promise<void> | void;

/** État et commandes des instantanés, possédés par la vue parente. */
export class BackupsState {
  items = $state<BackupInfo[]>([]);
  busy = $state(false);
  message = $state("");
  error = $state("");

  private readonly onvaultchanged: VaultChanged;
  private active = true;

  constructor(onvaultchanged: VaultChanged) {
    this.onvaultchanged = onvaultchanged;
  }

  destroy(): void {
    this.active = false;
  }

  async load(): Promise<void> {
    try {
      const items = await api.vaultBackupList();
      if (!this.active) return;
      this.items = items;
    } catch (e) {
      if (this.active) this.error = errorMessage(e);
    }
  }

  async create(): Promise<void> {
    this.message = "";
    this.error = "";
    this.busy = true;
    try {
      const created = await api.vaultBackupCreate();
      if (!this.active) return;
      await this.onvaultchanged();
      if (!this.active) return;
      await this.load();
      if (!this.active) return;
      this.message = `Sauvegarde ${created.name} créée.`;
    } catch (e) {
      if (this.active) this.error = errorMessage(e);
    } finally {
      if (this.active) this.busy = false;
    }
  }

  async restore(backup: BackupInfo): Promise<void> {
    if (
      !confirm(
        `Restaurer la sauvegarde « ${backup.name} » ?\n` +
          "Le contenu actuel du coffre sera remplacé (un instantané de sécurité sera créé avant).\n" +
          "Les modifications non enregistrées seront perdues.",
      )
    ) {
      return;
    }
    this.message = "";
    this.error = "";
    this.busy = true;
    try {
      await api.vaultBackupRestore(backup.name);
      if (!this.active) return;
      await this.onvaultchanged();
      if (!this.active) return;
      await this.load();
      if (!this.active) return;
      this.message = `Sauvegarde ${backup.name} restaurée.`;
    } catch (e) {
      if (this.active) this.error = errorMessage(e);
    } finally {
      if (this.active) this.busy = false;
    }
  }

  async remove(backup: BackupInfo): Promise<void> {
    if (!confirm(`Supprimer la sauvegarde « ${backup.name} » ?`)) return;
    this.message = "";
    this.error = "";
    this.busy = true;
    try {
      const items = await api.vaultBackupDelete(backup.name);
      if (!this.active) return;
      this.items = items;
      this.message = "Sauvegarde supprimée.";
    } catch (e) {
      if (this.active) this.error = errorMessage(e);
    } finally {
      if (this.active) this.busy = false;
    }
  }
}
