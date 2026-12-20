<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
  import * as api from "#lib/api.ts";
  import { errorMessage } from "#lib/errors.ts";
  import type { Settings } from "#lib/types.ts";
  import { SCHEME_EVENT, currentScheme, setScheme } from "#lib/theme.ts";
  import { BackupsState } from "#lib/components/settings/backups-state.svelte.ts";
  import type {
    SettingsViewProps,
    ThemeScheme,
    TransferFormat,
  } from "#lib/components/settings/model.ts";
  import AppearanceCard from "./settings/AppearanceCard.svelte";
  import BackupsCard from "./settings/BackupsCard.svelte";
  import GeneralSettingsCard from "./settings/GeneralSettingsCard.svelte";
  import ProtectionFactorsCard from "./settings/ProtectionFactorsCard.svelte";
  import TransferCard from "./settings/TransferCard.svelte";

  let {
    settings,
    vaultStatus,
    auditState,
    onsettingsupdated,
    onvaultchanged,
    onlocknow,
    onviewreview,
    onauditretry,
  }: SettingsViewProps = $props();

  let scheme = $state(currentScheme());
  // svelte-ignore state_referenced_locally
  let clipboardSeconds = $state(String(settings.clipboard_clear_seconds));
  // svelte-ignore state_referenced_locally
  let autoLockMinutes = $state(String(settings.auto_lock_minutes));
  // svelte-ignore state_referenced_locally
  let clearOnLock = $state(settings.clear_clipboard_on_lock);
  let settingsMessage = $state("");
  let settingsError = $state("");
  let settingsBusy = $state(false);

  function syncScheme() {
    scheme = currentScheme();
  }

  function chooseTheme(next: ThemeScheme) {
    setScheme(next);
    syncScheme();
  }

  // Le parent possède ce contrôleur pour coordonner sauvegardes et rekey.
  const backupsState = new BackupsState(() => onvaultchanged());
  let destroyed = false;

  onDestroy(() => {
    destroyed = true;
    backupsState.destroy();
  });

  onMount(() => {
    syncScheme();
    window.addEventListener(SCHEME_EVENT, syncScheme);
    void backupsState.load();
    return () => window.removeEventListener(SCHEME_EVENT, syncScheme);
  });

  async function saveSettings(patch?: Partial<Settings>) {
    settingsMessage = "";
    settingsError = "";
    settingsBusy = true;
    try {
      const next: Settings = {
        clipboard_clear_seconds: Number(clipboardSeconds),
        auto_lock_minutes: Number(autoLockMinutes),
        clear_clipboard_on_lock: clearOnLock,
        ...patch,
      };
      const updated = await api.settingsUpdate(next);
      if (destroyed) return;
      clipboardSeconds = String(updated.clipboard_clear_seconds);
      autoLockMinutes = String(updated.auto_lock_minutes);
      clearOnLock = updated.clear_clipboard_on_lock;
      onsettingsupdated(updated);
      settingsMessage = "Réglages enregistrés.";
    } catch (e) {
      if (!destroyed) settingsError = errorMessage(e);
    } finally {
      if (!destroyed) settingsBusy = false;
    }
  }

  // -- Sécurité du coffre -----------------------------------------------------
  let newPassword = $state("");
  let confirmPassword = $state("");
  // svelte-ignore state_referenced_locally
  let newKeyfile = $state(vaultStatus?.keyfile ?? "");
  let showNewPassword = $state(false);
  let securityMessage = $state("");
  let securityError = $state("");
  let securityBusy = $state(false);

  async function pickKeyfile() {
    const selected = await openDialog({
      title: "Choisir un fichier clé",
      filters: [
        {
          name: "Fichiers clés KeePass",
          extensions: ["key", "keyx", "txt", "bin"],
        },
        { name: "Tous les fichiers", extensions: ["*"] },
      ],
      multiple: false,
      ...(newKeyfile ? { defaultPath: newKeyfile } : {}),
    });
    if (destroyed || typeof selected !== "string") return;
    try {
      await api.keyfileCheck(selected);
      if (destroyed) return;
      newKeyfile = selected;
      securityError = "";
    } catch (e) {
      if (!destroyed) securityError = `Fichier clé illisible : ${errorMessage(e)}`;
    }
  }

  async function createKeyfile() {
    const name = vaultStatus?.path
      ? vaultStatus.path.replace(/\.kdbx$/i, "")
      : "coffre";
    const target = await saveDialog({
      title: "Créer un fichier clé",
      defaultPath: `${name}.key`,
      filters: [{ name: "Fichier clé KeePass", extensions: ["key"] }],
    });
    if (destroyed || typeof target !== "string") return;
    try {
      await api.keyfileGenerate(target);
      if (destroyed) return;
      newKeyfile = target;
      securityError = "";
    } catch (e) {
      if (!destroyed) securityError = errorMessage(e);
    }
  }

  async function rekey(event?: SubmitEvent) {
    event?.preventDefault();
    if (destroyed) return;
    securityMessage = "";
    securityError = "";
    if (!newPassword && !newKeyfile.trim()) {
      securityError = "Mot de passe ou fichier clé requis.";
      return;
    }
    if (newPassword !== confirmPassword) {
      securityError = "Les mots de passe ne correspondent pas.";
      return;
    }
    if (
      !confirm(
        "Changer les facteurs de protection du coffre ?\n" +
          "Le coffre sera re-chiffré atomiquement ; le .bak roulant lié à l'ancien facteur sera supprimé.",
      )
    ) {
      return;
    }
    let deleteSnapshots = true;
    let snapshotCount = backupsState.items.length;
    try {
      snapshotCount = (await api.vaultBackupList()).length;
    } catch {
      // La liste affichée reste la meilleure estimation disponible.
    }
    if (destroyed) return;
    if (snapshotCount > 0) {
      deleteSnapshots = confirm(
        `${snapshotCount} instantané(s) .bak horodaté(s) existent.\n\n` +
          "OK : les supprimer aussi (recommandé : aucune copie ouvrable avec l'ancien facteur).\n" +
          "Annuler : les conserver (ils resteront ouvrables avec l'ancien facteur et ne seront pas restaurables avec le nouveau).",
      );
    }
    securityBusy = true;
    try {
      await api.vaultRekey(
        newPassword,
        newKeyfile.trim() || null,
        deleteSnapshots,
      );
      if (destroyed) return;
      newPassword = "";
      confirmPassword = "";
      await onvaultchanged();
      if (destroyed) return;
      await backupsState.load();
      if (destroyed) return;
      securityMessage = deleteSnapshots
        ? "Facteurs de protection mis à jour ; anciennes sauvegardes supprimées."
        : "Facteurs de protection mis à jour ; instantanés horodatés conservés (ouvrables avec l'ancien facteur).";
    } catch (e) {
      if (!destroyed) securityError = errorMessage(e);
    } finally {
      if (!destroyed) securityBusy = false;
    }
  }

  async function restoreBackup() {
    if (destroyed) return;
    if (
      !confirm(
        "Restaurer la sauvegarde .bak roulante ?\nLe contenu actuel du coffre sera remplacé par cette version (un instantané de sécurité sera créé avant).",
      )
    ) {
      return;
    }
    securityMessage = "";
    securityError = "";
    securityBusy = true;
    try {
      await api.vaultRestoreBackup();
      if (destroyed) return;
      await onvaultchanged();
      if (destroyed) return;
      await backupsState.load();
      if (destroyed) return;
      securityMessage = "Sauvegarde restaurée.";
    } catch (e) {
      if (!destroyed) securityError = errorMessage(e);
    } finally {
      if (!destroyed) securityBusy = false;
    }
  }

  // -- Import / export --------------------------------------------------------
  let transferMessage = $state("");
  let transferError = $state("");
  let transferBusy = $state(false);

  async function exportVault(format: TransferFormat) {
    if (destroyed) return;
    transferMessage = "";
    transferError = "";
    const target = await saveDialog({
      title: `Exporter le coffre en ${format.toUpperCase()}`,
      defaultPath: `crypte-export.${format}`,
      filters: [
        {
          name: format === "json" ? "Export JSON" : "Export CSV",
          extensions: [format],
        },
      ],
    });
    if (destroyed || typeof target !== "string") return;
    if (
      !confirm(
        "Le fichier d'export contiendra les mots de passe et secrets EN CLAIR.\n" +
          "Continuer ?",
      )
    ) {
      return;
    }
    transferBusy = true;
    try {
      const count = await api.vaultExport(target, format);
      if (destroyed) return;
      transferMessage = `${count} entrée(s) exportée(s) vers ${target} (fichier en clair, permissions propriétaire).`;
    } catch (e) {
      if (!destroyed) transferError = errorMessage(e);
    } finally {
      if (!destroyed) transferBusy = false;
    }
  }

  async function importVault(format: TransferFormat) {
    if (destroyed) return;
    transferMessage = "";
    transferError = "";
    const source = await openDialog({
      title: `Importer un fichier ${format.toUpperCase()}`,
      filters: [
        {
          name: format === "json" ? "Fichier JSON" : "Fichier CSV",
          extensions: [format],
        },
      ],
      multiple: false,
    });
    if (destroyed || typeof source !== "string") return;
    transferBusy = true;
    try {
      const report = await api.vaultImport(source, format);
      if (destroyed) return;
      await onvaultchanged();
      if (destroyed) return;
      transferMessage =
        `${report.imported} entrée(s) importée(s), ${report.skipped} doublon(s) ignoré(s)` +
        (report.errors.length ? `, ${report.errors.length} erreur(s).` : ".");
      if (report.errors.length > 0) {
        transferError = report.errors.join("\n");
      }
    } catch (e) {
      if (!destroyed) transferError = errorMessage(e);
    } finally {
      if (!destroyed) transferBusy = false;
    }
  }
</script>

<section class="view view--scroll" aria-labelledby="settings-title">
  <div class="page">
    <div class="page-head">
      <div class="page-head__text">
        <p class="eyebrow">Outils</p>
        <h2 id="settings-title">Réglages</h2>
        <p class="page-lede">
          Apparence, sécurité et données de votre coffre.
        </p>
      </div>
    </div>

    <div class="settings-grid">
      <AppearanceCard {scheme} onchoose={chooseTheme} />

      <BackupsCard
        backups={backupsState.items}
        busy={backupsState.busy}
        message={backupsState.message}
        error={backupsState.error}
        {vaultStatus}
        oncreate={() => void backupsState.create()}
        onrestore={(backup) => void backupsState.restore(backup)}
        ondelete={(backup) => void backupsState.remove(backup)}
      />

      <GeneralSettingsCard
        bind:clipboardSeconds
        bind:autoLockMinutes
        bind:clearOnLock
        busy={settingsBusy}
        message={settingsMessage}
        error={settingsError}
        {auditState}
        onsave={saveSettings}
        {onviewreview}
        {onauditretry}
        {onlocknow}
      />

      <ProtectionFactorsCard
        bind:newPassword
        bind:confirmPassword
        bind:newKeyfile
        bind:showNewPassword
        busy={securityBusy}
        message={securityMessage}
        error={securityError}
        {vaultStatus}
        onrekey={rekey}
        onpickkeyfile={pickKeyfile}
        oncreatekeyfile={createKeyfile}
        onrestorebackup={restoreBackup}
      />

      <TransferCard
        busy={transferBusy}
        message={transferMessage}
        error={transferError}
        onexport={exportVault}
        onimport={importVault}
      />

      <div class="about-card">
        <span><strong>Crypte</strong> · application locale, 2026</span>
        <span>Local-first · zéro connaissance · aucune donnée envoyée</span>
      </div>
    </div>
  </div>
</section>
