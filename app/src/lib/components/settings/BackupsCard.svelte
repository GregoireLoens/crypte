<script lang="ts">
  import {
    backupDateTime,
    formatBackupLabel,
    formatBytes,
  } from "#lib/format.ts";
  import type { BackupInfo, VaultStatus } from "#lib/types.ts";
  import Icon from "../Icon.svelte";

  let {
    backups,
    busy,
    message,
    error,
    vaultStatus,
    oncreate,
    onrestore,
    ondelete,
  }: {
    backups: BackupInfo[];
    busy: boolean;
    message: string;
    error: string;
    vaultStatus: VaultStatus | null;
    oncreate: () => void;
    onrestore: (backup: BackupInfo) => void;
    ondelete: (backup: BackupInfo) => void;
  } = $props();
</script>

<section class="settings-card" aria-labelledby="settings-backups-title">
  <div class="settings-card__head">
    <h2 id="settings-backups-title">Sauvegardes <code>.bak</code></h2>
    <p>
      Créez un instantané horodaté de la version enregistrée du coffre
      (copie chiffrée, permissions <code>0600</code>), à côté du fichier
      <code>.kdbx</code>. Le <code>.bak</code> roulant automatique reste
      créé à chaque sauvegarde.
    </p>
  </div>
  <div class="button-row">
    <button
      class="btn btn--primary"
      type="button"
      disabled={busy || !vaultStatus}
      onclick={oncreate}
    >
      <Icon name="backup" class="icon--sm" />Créer un .bak maintenant
    </button>
    <span class="field__hint">
      {backups.length} instantané{backups.length > 1 ? "s" : ""} horodaté{backups.length >
      1
        ? "s"
        : ""}
    </span>
  </div>
  {#if error}
    <div class="form-summary" role="alert">
      <strong class="preline">{error}</strong>
    </div>
  {/if}
  {#if message}
    <p class="field__hint" role="status">{message}</p>
  {/if}
  {#if backups.length === 0}
    <p class="field__hint">
      Aucun instantané horodaté pour l’instant. Le bouton en crée un en
      un clic (les modifications en attente sont d’abord enregistrées).
    </p>
  {:else}
    <ul class="backup-list" aria-label="Instantanés .bak horodatés">
      {#each backups as backup (backup.name)}
        <li class="backup-item">
          <div class="backup-item__text">
            <strong>
              <time datetime={backupDateTime(backup.name) ?? undefined}>
                {formatBackupLabel(backup.name)}
              </time>
            </strong>
            <span class="field__hint"
              >{backup.name} · {formatBytes(backup.size_bytes)}</span
            >
          </div>
          <div class="backup-item__actions">
            <button
              class="btn btn--outlined btn--sm"
              type="button"
              disabled={busy}
              aria-label={`Restaurer la sauvegarde ${backup.name}`}
              onclick={() => onrestore(backup)}
            >
              <Icon name="history" class="icon--sm" />Restaurer
            </button>
            <button
              class="icon-btn danger"
              type="button"
              disabled={busy}
              title="Supprimer la sauvegarde"
              aria-label={`Supprimer la sauvegarde ${backup.name}`}
              onclick={() => ondelete(backup)}
            >
              <Icon name="delete" class="icon--sm" />
            </button>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .preline {
    white-space: pre-line;
  }

  .backup-list {
    list-style: none;
    margin: 10px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .backup-item {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 10px;
    border: 1px solid var(--md-sys-color-outline-variant);
    border-radius: var(--md-sys-shape-corner-medium, 12px);
  }

  .backup-item__text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .backup-item__text .field__hint {
    word-break: break-all;
  }

  .backup-item__actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }
</style>
