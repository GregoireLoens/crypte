<script lang="ts">
  import { onMount } from "svelte";
  import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
  import * as api from "$lib/api";
  import type { AuditReport, Settings, VaultStatus } from "$lib/types";
  import { SCHEME_EVENT, currentScheme, setScheme } from "$lib/theme";
  import Icon from "./Icon.svelte";

  let {
    settings,
    vaultStatus,
    auditReport,
    onsettingsupdated,
    onvaultchanged,
    onlocknow,
    onviewreview,
  }: {
    settings: Settings;
    vaultStatus: VaultStatus | null;
    auditReport: AuditReport | null;
    onsettingsupdated: (settings: Settings) => void;
    onvaultchanged: () => Promise<void> | void;
    onlocknow: () => void;
    onviewreview: () => void;
  } = $props();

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

  function chooseTheme(next: "calcaire" | "encre") {
    setScheme(next);
    syncScheme();
  }

  onMount(() => {
    syncScheme();
    window.addEventListener(SCHEME_EVENT, syncScheme);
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
      clipboardSeconds = String(updated.clipboard_clear_seconds);
      autoLockMinutes = String(updated.auto_lock_minutes);
      clearOnLock = updated.clear_clipboard_on_lock;
      onsettingsupdated(updated);
      settingsMessage = "Réglages enregistrés.";
    } catch (e) {
      settingsError = String(e);
    } finally {
      settingsBusy = false;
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

  const newKeyfileName = $derived(
    newKeyfile ? (newKeyfile.split(/[\\/]/).pop() ?? newKeyfile) : "",
  );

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
    if (typeof selected !== "string") return;
    try {
      await api.keyfileCheck(selected);
      newKeyfile = selected;
      securityError = "";
    } catch (e) {
      securityError = `Fichier clé illisible : ${e}`;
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
    if (typeof target !== "string") return;
    try {
      await api.keyfileGenerate(target);
      newKeyfile = target;
      securityError = "";
    } catch (e) {
      securityError = String(e);
    }
  }

  async function rekey(event?: SubmitEvent) {
    event?.preventDefault();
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
          "Le coffre sera re-chiffré et les sauvegardes .bak utilisant l'ancien facteur seront supprimées.",
      )
    ) {
      return;
    }
    securityBusy = true;
    try {
      await api.vaultRekey(newPassword, newKeyfile.trim() || null);
      newPassword = "";
      confirmPassword = "";
      await onvaultchanged();
      securityMessage = "Facteurs de protection mis à jour.";
    } catch (e) {
      securityError = String(e);
    } finally {
      securityBusy = false;
    }
  }

  async function restoreBackup() {
    if (
      !confirm(
        "Restaurer la sauvegarde .bak ?\nLe contenu actuel du coffre sera remplacé par cette version.",
      )
    ) {
      return;
    }
    securityMessage = "";
    securityError = "";
    securityBusy = true;
    try {
      await api.vaultRestoreBackup();
      await onvaultchanged();
      securityMessage = "Sauvegarde restaurée.";
    } catch (e) {
      securityError = String(e);
    } finally {
      securityBusy = false;
    }
  }

  // -- Import / export --------------------------------------------------------
  let transferMessage = $state("");
  let transferError = $state("");
  let transferBusy = $state(false);

  async function exportVault(format: "json" | "csv") {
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
    if (typeof target !== "string") return;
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
      transferMessage = `${count} entrée(s) exportée(s) vers ${target} (fichier en clair, permissions propriétaire).`;
    } catch (e) {
      transferError = String(e);
    } finally {
      transferBusy = false;
    }
  }

  async function importVault(format: "json" | "csv") {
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
    if (typeof source !== "string") return;
    transferBusy = true;
    try {
      const report = await api.vaultImport(source, format);
      await onvaultchanged();
      transferMessage =
        `${report.imported} entrée(s) importée(s), ${report.skipped} doublon(s) ignoré(s)` +
        (report.errors.length ? `, ${report.errors.length} erreur(s).` : ".");
      if (report.errors.length > 0) {
        transferError = report.errors.join("\n");
      }
    } catch (e) {
      transferError = String(e);
    } finally {
      transferBusy = false;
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
      <section class="settings-card" aria-labelledby="settings-theme-title">
        <div class="settings-card__head">
          <h2 id="settings-theme-title">Apparence</h2>
          <p>
            Choisissez le thème du coffre. Le logo garde les mêmes couleurs dans
            les deux modes.
          </p>
        </div>
        <div class="theme-choices" role="radiogroup" aria-label="Thème de l’application">
          <label class="theme-option">
            <input
              type="radio"
              name="app-theme"
              value="calcaire"
              checked={scheme === "calcaire"}
              onchange={() => chooseTheme("calcaire")}
            />
            <span class="theme-preview theme-preview--light" aria-hidden="true">
              <span class="theme-preview__sidebar"></span>
              <span class="theme-preview__body"
                ><span></span><span></span><span></span></span
              >
            </span>
            <span class="theme-option__text"
              ><strong>Clair</strong><small>Vif et lumineux, sur fond calcaire</small></span
            >
            <span class="icon icon--sm theme-option__check" aria-hidden="true"
              ><Icon name="check_circle" class="icon--sm" /></span
            >
          </label>
          <label class="theme-option">
            <input
              type="radio"
              name="app-theme"
              value="encre"
              checked={scheme === "encre"}
              onchange={() => chooseTheme("encre")}
            />
            <span class="theme-preview theme-preview--dark" aria-hidden="true">
              <span class="theme-preview__sidebar"></span>
              <span class="theme-preview__body"
                ><span></span><span></span><span></span></span
              >
            </span>
            <span class="theme-option__text"
              ><strong>Sombre</strong><small>Contrasté, sur encre bleu nuit</small></span
            >
            <span class="icon icon--sm theme-option__check" aria-hidden="true"
              ><Icon name="check_circle" class="icon--sm" /></span
            >
          </label>
        </div>
      </section>

      <section class="settings-card" aria-labelledby="settings-security-title">
        <div class="settings-card__head">
          <h2 id="settings-security-title">Sécurité &amp; confidentialité</h2>
          <p>Des garde-fous appliqués localement à votre coffre.</p>
        </div>
        <div class="setting-row">
          <div class="setting-row__text">
            <label class="setting-row__title" for="autolock"
              >Verrouillage automatique</label
            >
            <p class="setting-row__desc">
              Verrouille le coffre après une période d’inactivité (les
              modifications en cours sont enregistrées).
            </p>
          </div>
          <div class="select-wrap">
            <select
              id="autolock"
              class="select"
              bind:value={autoLockMinutes}
              onchange={() => saveSettings()}
              disabled={settingsBusy}
            >
              <option value="0">Jamais</option>
              <option value="1">1 minute</option>
              <option value="5">5 minutes</option>
              <option value="15">15 minutes</option>
              <option value="30">30 minutes</option>
              <option value="60">60 minutes</option>
            </select>
            <Icon name="expand_more" class="icon--sm select-wrap__icon" />
          </div>
        </div>
        <div class="setting-row">
          <div class="setting-row__text">
            <label class="setting-row__title" for="clipboard-delay"
              >Délai d’effacement du presse-papiers</label
            >
            <p class="setting-row__desc">
              Vide le presse-papiers après la copie d’un secret.
            </p>
          </div>
          <div class="select-wrap">
            <select
              id="clipboard-delay"
              class="select"
              bind:value={clipboardSeconds}
              onchange={() => saveSettings()}
              disabled={settingsBusy}
            >
              <option value="5">5 secondes</option>
              <option value="10">10 secondes</option>
              <option value="20">20 secondes</option>
              <option value="30">30 secondes</option>
              <option value="60">60 secondes</option>
              <option value="120">120 secondes</option>
            </select>
            <Icon name="expand_more" class="icon--sm select-wrap__icon" />
          </div>
        </div>
        <div class="setting-row">
          <div class="setting-row__text">
            <label class="setting-row__title" for="clear-on-lock"
              >Effacer le presse-papiers au verrouillage</label
            >
            <p class="setting-row__desc">
              Efface immédiatement le presse-papiers lors d’un verrouillage
              manuel ou automatique.
            </p>
          </div>
          <label class="switch">
            <input
              id="clear-on-lock"
              type="checkbox"
              bind:checked={clearOnLock}
              onchange={() => saveSettings()}
              aria-label="Effacer le presse-papiers au verrouillage"
            /><span class="switch__track"><span class="switch__thumb"></span></span>
          </label>
        </div>
        <div class="setting-row">
          <div class="setting-row__text">
            <span class="setting-row__title">Mots de passe à vérifier</span>
            <p class="setting-row__desc">
              {auditReport
                ? `${auditReport.weak.length} faible(s), ${auditReport.reused.length} mot(s) de passe réutilisé(s), ${auditReport.old.length} ancien(s).`
                : "Analyse locale du coffre en cours…"}
            </p>
          </div>
          <button
            class="btn btn--outlined btn--sm"
            type="button"
            onclick={onviewreview}
          >
            <Icon name="shield" class="icon--sm" />Voir
          </button>
        </div>
        <div class="setting-row">
          <div class="setting-row__text">
            <span class="setting-row__title">Verrouiller maintenant</span>
            <p class="setting-row__desc">
              Masque le coffre jusqu’à la saisie des facteurs de déverrouillage.
            </p>
          </div>
          <button
            class="btn btn--outlined btn--sm"
            type="button"
            onclick={onlocknow}
          >
            <Icon name="lock" class="icon--sm" />Verrouiller
          </button>
        </div>
        {#if settingsError}
          <div class="form-summary" role="alert">
            <strong>{settingsError}</strong>
          </div>
        {/if}
        {#if settingsMessage}
          <p class="field__hint" role="status">{settingsMessage}</p>
        {/if}
        <p class="field__hint">
          Vérification des fuites en ligne (Have I Been Pwned) non activée :
          Crypte n’effectue aucune requête réseau.
        </p>
      </section>

      <section class="settings-card" aria-labelledby="settings-factors-title">
        <div class="settings-card__head">
          <h2 id="settings-factors-title">Facteurs de protection</h2>
          <p>
            Changez le mot de passe maître et/ou le fichier clé. Le coffre est
            re-chiffré atomiquement ; les sauvegardes <code>.bak</code> liées à
            l’ancien facteur sont supprimées.
          </p>
        </div>
        <form class="form-grid" onsubmit={rekey}>
          <div class="field">
            <label for="s-new-pw">Nouveau mot de passe maître</label>
            <div class="input-affix">
              <input
                id="s-new-pw"
                type={showNewPassword ? "text" : "password"}
                autocomplete="new-password"
                placeholder="Laisser vide si fichier clé seul"
                bind:value={newPassword}
              />
              <div class="input-affix__actions">
                <button
                  class="icon-btn"
                  type="button"
                  title={showNewPassword
                    ? "Masquer le mot de passe"
                    : "Afficher le mot de passe"}
                  aria-label={showNewPassword
                    ? "Masquer le mot de passe"
                    : "Afficher le mot de passe"}
                  aria-pressed={showNewPassword}
                  onclick={() => (showNewPassword = !showNewPassword)}
                >
                  <Icon
                    name={showNewPassword ? "visibility_off" : "visibility"}
                    class="icon--sm"
                  />
                </button>
              </div>
            </div>
          </div>
          <div class="field">
            <label for="s-confirm-pw">Confirmer le mot de passe</label>
            <input
              id="s-confirm-pw"
              type={showNewPassword ? "text" : "password"}
              autocomplete="new-password"
              placeholder="Répéter le mot de passe"
              bind:value={confirmPassword}
            />
          </div>
          <div class="field field--full">
            <label for="s-keyfile">Fichier clé (facultatif)</label>
            <div class="keyfile-row">
              <input
                id="s-keyfile"
                type="text"
                placeholder="Aucun fichier clé"
                bind:value={newKeyfile}
              />
              <button
                class="btn btn--outlined btn--sm"
                type="button"
                onclick={pickKeyfile}
              >
                Choisir…
              </button>
              <button
                class="btn btn--outlined btn--sm"
                type="button"
                onclick={createKeyfile}
              >
                Générer…
              </button>
              {#if newKeyfile}
                <button
                  class="icon-btn danger"
                  type="button"
                  title="Retirer le fichier clé"
                  aria-label="Retirer le fichier clé"
                  onclick={() => (newKeyfile = "")}
                >
                  <Icon name="close" class="icon--sm" />
                </button>
              {/if}
            </div>
            {#if newKeyfileName}
              <span class="field__hint">Fichier clé : {newKeyfileName}</span>
            {/if}
          </div>
          {#if securityError}
            <div class="form-summary field--full" role="alert">
              <strong class="preline">{securityError}</strong>
            </div>
          {/if}
          {#if securityMessage}
            <p class="field__hint field--full" role="status">{securityMessage}</p>
          {/if}
          <div class="field--full panel-actions">
            <button class="btn btn--primary" type="submit" disabled={securityBusy}>
              <Icon name="shield-check" class="icon--sm" />Appliquer le nouveau
              facteur
            </button>
            <button
              class="btn btn--outlined"
              type="button"
              disabled={securityBusy || !vaultStatus?.backup_available}
              onclick={restoreBackup}
            >
              <Icon name="history" class="icon--sm" />Restaurer la sauvegarde
              .bak
            </button>
            {#if !vaultStatus?.backup_available}
              <span class="field__hint">Aucune sauvegarde disponible.</span>
            {/if}
          </div>
        </form>
      </section>

      <section class="settings-card" aria-labelledby="settings-transfer-title">
        <div class="settings-card__head">
          <h2 id="settings-transfer-title">Import / Export</h2>
          <p>
            Les exports contiennent les secrets <strong>en clair</strong>
            (mots de passe, notes, TOTP, champs personnalisés), écrits
            atomiquement avec des permissions propriétaire (<code>0600</code>).
            Le JSON conserve tous les champs ; le CSV suit les colonnes
            KeePassXC. Les doublons sont ignorés à l’import.
          </p>
        </div>
        <div class="button-row">
          <button
            class="btn btn--outlined"
            type="button"
            disabled={transferBusy}
            onclick={() => exportVault("json")}
          >
            <Icon name="download" class="icon--sm" />Exporter en JSON
          </button>
          <button
            class="btn btn--outlined"
            type="button"
            disabled={transferBusy}
            onclick={() => exportVault("csv")}
          >
            <Icon name="download" class="icon--sm" />Exporter en CSV
          </button>
          <button
            class="btn btn--outlined"
            type="button"
            disabled={transferBusy}
            onclick={() => importVault("json")}
          >
            <Icon name="upload" class="icon--sm" />Importer un JSON
          </button>
          <button
            class="btn btn--outlined"
            type="button"
            disabled={transferBusy}
            onclick={() => importVault("csv")}
          >
            <Icon name="upload" class="icon--sm" />Importer un CSV
          </button>
        </div>
        {#if transferError}
          <div class="form-summary" role="alert">
            <strong class="preline">{transferError}</strong>
          </div>
        {/if}
        {#if transferMessage}
          <p class="field__hint" role="status">{transferMessage}</p>
        {/if}
      </section>

      <div class="about-card">
        <span><strong>Crypte</strong> · application locale, 2026</span>
        <span>Local-first · zéro connaissance · aucune donnée envoyée</span>
      </div>
    </div>
  </div>
</section>

<style>
  .keyfile-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .keyfile-row input {
    flex: 1;
    min-width: 0;
  }

  .button-row,
  .panel-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .preline {
    white-space: pre-line;
  }

  @media (max-width: 520px) {
    .keyfile-row {
      flex-wrap: wrap;
    }

    .keyfile-row input {
      flex: 1 1 100%;
    }
  }
</style>
