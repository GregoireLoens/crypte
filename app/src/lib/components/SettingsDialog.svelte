<script lang="ts">
  import { onMount } from "svelte";
  import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
  import * as api from "$lib/api";
  import type {
    AuditEntry,
    AuditReport,
    Settings,
    VaultStatus,
  } from "$lib/types";
  import Icon from "./Icon.svelte";

  let {
    settings,
    vaultStatus,
    onclose,
    onsettingsupdated,
    onvaultchanged,
    onselectentry,
  }: {
    settings: Settings;
    vaultStatus: VaultStatus | null;
    onclose: () => void;
    onsettingsupdated: (settings: Settings) => void;
    onvaultchanged: () => Promise<void> | void;
    onselectentry: (uuid: string) => void;
  } = $props();

  type Tab = "general" | "security" | "transfer" | "audit";
  let tab = $state<Tab>("general");

  // -- Réglages généraux ------------------------------------------------------
  // svelte-ignore state_referenced_locally
  let clipboardSeconds = $state(String(settings.clipboard_clear_seconds));
  // svelte-ignore state_referenced_locally
  let autoLockMinutes = $state(String(settings.auto_lock_minutes));
  // svelte-ignore state_referenced_locally
  let clearOnLock = $state(settings.clear_clipboard_on_lock);
  let settingsMessage = $state("");
  let settingsError = $state("");
  let settingsBusy = $state(false);

  async function saveSettings(event?: SubmitEvent) {
    event?.preventDefault();
    settingsMessage = "";
    settingsError = "";
    settingsBusy = true;
    try {
      const updated = await api.settingsUpdate({
        clipboard_clear_seconds: Number(clipboardSeconds),
        auto_lock_minutes: Number(autoLockMinutes),
        clear_clipboard_on_lock: clearOnLock,
      });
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

  // -- Audit local ------------------------------------------------------------
  let auditReport = $state<AuditReport | null>(null);
  let auditLoading = $state(false);
  let auditError = $state("");

  async function loadAudit() {
    auditLoading = true;
    auditError = "";
    try {
      auditReport = await api.vaultAudit();
    } catch (e) {
      auditError = String(e);
    } finally {
      auditLoading = false;
    }
  }

  onMount(() => {
    loadAudit();
  });

  function pickEntry(uuid: string) {
    onselectentry(uuid);
    onclose();
  }

  function scoreLabel(score: number) {
    if (score >= 4) return "fort";
    if (score === 3) return "solide";
    if (score === 2) return "moyen";
    return "faible";
  }

  function entryLabel(entry: AuditEntry) {
    return entry.group
      ? `${entry.title} — ${entry.group}`
      : entry.title || "(sans titre)";
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="overlay"
  role="dialog"
  aria-modal="true"
  aria-label="Réglages et sécurité"
  tabindex="-1"
  onkeydown={(event) => event.key === "Escape" && onclose()}
  onclick={(event) => event.target === event.currentTarget && onclose()}
>
  <div class="dialog settings-dialog">
    <div class="dialog__head">
      <div class="dialog__title">
        <p class="eyebrow">Coffre personnel</p>
        <h2>Réglages &amp; sécurité</h2>
        <p>
          Paramètres locaux, facteurs de protection, transfert et audit du
          coffre.
        </p>
      </div>
      <button
        class="icon-btn"
        type="button"
        aria-label="Fermer"
        title="Fermer"
        onclick={onclose}
      >
        <Icon name="x" />
      </button>
    </div>

    <div class="tabs" role="tablist" aria-label="Sections des réglages">
      <button
        class="tab"
        class:is-active={tab === "general"}
        type="button"
        role="tab"
        aria-selected={tab === "general"}
        onclick={() => (tab = "general")}
      >
        <Icon name="settings" class="icon--sm" />Général
      </button>
      <button
        class="tab"
        class:is-active={tab === "security"}
        type="button"
        role="tab"
        aria-selected={tab === "security"}
        onclick={() => (tab = "security")}
      >
        <Icon name="shield-check" class="icon--sm" />Sécurité
      </button>
      <button
        class="tab"
        class:is-active={tab === "transfer"}
        type="button"
        role="tab"
        aria-selected={tab === "transfer"}
        onclick={() => (tab = "transfer")}
      >
        <Icon name="upload" class="icon--sm" />Import / Export
      </button>
      <button
        class="tab"
        class:is-active={tab === "audit"}
        type="button"
        role="tab"
        aria-selected={tab === "audit"}
        onclick={() => (tab = "audit")}
      >
        <Icon name="audit" class="icon--sm" />Audit
      </button>
    </div>

    <div class="dialog__body settings-body">
      {#if tab === "general"}
        <form class="panel" onsubmit={saveSettings}>
          <div class="field">
            <label for="s-clipboard">Effacement du presse-papiers</label>
            <select id="s-clipboard" bind:value={clipboardSeconds}>
              <option value="5">5 secondes</option>
              <option value="10">10 secondes</option>
              <option value="20">20 secondes</option>
              <option value="30">30 secondes</option>
              <option value="60">60 secondes</option>
              <option value="120">120 secondes</option>
            </select>
            <span class="field__hint"
              >Délai avant effacement automatique du presse-papiers après une
              copie.</span
            >
          </div>
          <div class="field">
            <label for="s-autolock">Verrouillage automatique</label>
            <select id="s-autolock" bind:value={autoLockMinutes}>
              <option value="0">Jamais</option>
              <option value="1">1 minute d’inactivité</option>
              <option value="5">5 minutes d’inactivité</option>
              <option value="10">10 minutes d’inactivité</option>
              <option value="15">15 minutes d’inactivité</option>
              <option value="30">30 minutes d’inactivité</option>
              <option value="60">60 minutes d’inactivité</option>
            </select>
            <span class="field__hint"
              >En cas de verrouillage automatique, les modifications en cours
              sont enregistrées.</span
            >
          </div>
          <div class="field">
            <label class="md-check">
              <input type="checkbox" bind:checked={clearOnLock} /><span
                class="box"><Icon name="check" fill /></span
              >Effacer le presse-papiers au verrouillage
            </label>
          </div>
          {#if settingsError}
            <div class="error-banner" role="alert">
              <Icon name="alert" class="icon--sm" />
              <span>{settingsError}</span>
            </div>
          {/if}
          {#if settingsMessage}
            <p class="notice notice--ok" role="status">{settingsMessage}</p>
          {/if}
          <div class="panel-actions">
            <button class="btn btn--primary" type="submit" disabled={settingsBusy}>
              <Icon name="check" class="icon--sm" />Enregistrer les réglages
            </button>
          </div>
        </form>
      {:else if tab === "security"}
        <form class="panel" onsubmit={rekey}>
          <div>
            <h3 class="panel-title">Changer les facteurs de protection</h3>
            <p class="panel-note">
              Le coffre sera ré-chiffré atomiquement avec le nouveau mot de
              passe et/ou fichier clé. Les sauvegardes <code>.bak</code>
              utilisant l’ancien facteur sont supprimées.
            </p>
          </div>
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
                    name={showNewPassword ? "eye-off" : "eye"}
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
          <div class="field">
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
                  <Icon name="x" class="icon--sm" />
                </button>
              {/if}
            </div>
            {#if newKeyfileName}
              <span class="field__hint">Fichier clé : {newKeyfileName}</span>
            {/if}
          </div>
          {#if securityError}
            <div class="error-banner" role="alert">
              <Icon name="alert" class="icon--sm" />
              <span class="preline">{securityError}</span>
            </div>
          {/if}
          {#if securityMessage}
            <p class="notice notice--ok" role="status">{securityMessage}</p>
          {/if}
          <div class="panel-actions">
            <button class="btn btn--primary" type="submit" disabled={securityBusy}>
              <Icon name="shield-check" class="icon--sm" />Appliquer le nouveau
              facteur
            </button>
          </div>
        </form>

        <div class="panel">
          <div>
            <h3 class="panel-title">Sauvegarde de secours</h3>
            <p class="panel-note">
              Crypte conserve la version précédente du coffre dans un fichier
              <code>.bak</code> à chaque sauvegarde. La restauration remplace le
              coffre actuel par cette version.
            </p>
          </div>
          <div class="panel-actions">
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
        </div>
      {:else if tab === "transfer"}
        <div class="panel">
          <div>
            <h3 class="panel-title">Exporter le coffre</h3>
            <p class="panel-note">
              Les exports contiennent les secrets <strong>en clair</strong>
              (mots de passe, notes, TOTP, champs personnalisés). Ils sont
              écrits atomiquement avec des permissions propriétaire
              (<code>0600</code>). Le JSON conserve tous les champs ; le CSV
              suit les colonnes KeePassXC et ne transporte pas les champs
              personnalisés.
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
          </div>
        </div>

        <div class="panel">
          <div>
            <h3 class="panel-title">Importer des entrées</h3>
            <p class="panel-note">
              Importe un export Crypte (JSON/CSV) ou un CSV KeePassXC. Les
              doublons (même groupe, titre, identifiant et URL) sont ignorés.
              Les entrées importées sont enregistrées avec un backup
              <code>.bak</code> de la version précédente.
            </p>
          </div>
          <div class="button-row">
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
            <div class="error-banner" role="alert">
              <Icon name="alert" class="icon--sm" />
              <span class="preline">{transferError}</span>
            </div>
          {/if}
          {#if transferMessage}
            <p class="notice notice--ok" role="status">{transferMessage}</p>
          {/if}
        </div>
      {:else}
        <div class="panel">
          <div class="audit-head">
            <div>
              <h3 class="panel-title">Audit local du coffre</h3>
              <p class="panel-note">
                Mots de passe faibles, réutilisés ou anciens (plus de 180
                jours). Analyse 100 % locale — aucune donnée ne quitte
                l’appareil.
              </p>
            </div>
            <button
              class="btn btn--outlined btn--sm"
              type="button"
              disabled={auditLoading}
              onclick={loadAudit}
            >
              <Icon name="refresh" class="icon--sm" />Actualiser
            </button>
          </div>
          {#if auditError}
            <div class="error-banner" role="alert">
              <Icon name="alert" class="icon--sm" />
              <span>{auditError}</span>
            </div>
          {:else if auditLoading && !auditReport}
            <p class="panel-note">Analyse en cours…</p>
          {:else if auditReport}
            <div class="audit-stats">
              <div class="stat">
                <strong>{auditReport.total_entries}</strong><span>entrées</span>
              </div>
              <div class="stat stat--danger">
                <strong>{auditReport.weak.length}</strong><span>faibles</span>
              </div>
              <div class="stat stat--warn">
                <strong>{auditReport.reused.length}</strong
                ><span>réutilisés</span>
              </div>
              <div class="stat">
                <strong>{auditReport.old.length}</strong><span>anciens</span>
              </div>
              <div class="stat">
                <strong>{auditReport.without_totp}</strong
                ><span>sans TOTP</span>
              </div>
            </div>

            <div class="audit-block">
              <h4>Mots de passe faibles ({auditReport.weak.length})</h4>
              {#if auditReport.weak.length === 0}
                <p class="panel-note">Aucun mot de passe faible détecté.</p>
              {:else}
                {#each auditReport.weak as entry (entry.uuid)}
                  <button
                    class="audit-row"
                    type="button"
                    onclick={() => pickEntry(entry.uuid)}
                  >
                    <span class="audit-row__main"
                      ><strong>{entry.title || "(sans titre)"}</strong
                      ><span>{entryLabel(entry)}</span></span
                    >
                    <span class="badge badge--danger"
                      >{scoreLabel(entry.score)} · {entry.length} car.</span
                    >
                  </button>
                {/each}
              {/if}
            </div>

            <div class="audit-block">
              <h4>
                Mots de passe réutilisés ({auditReport.reused.length} groupe{auditReport.reused.length >
                1
                  ? "s"
                  : ""})
              </h4>
              {#if auditReport.reused.length === 0}
                <p class="panel-note">Aucun mot de passe réutilisé.</p>
              {:else}
                {#each auditReport.reused as group (group.entries[0]?.uuid ?? "")}
                  <div class="reused-group">
                    <span class="badge badge--warn"
                      >{group.count} entrées partagent ce mot de passe</span
                    >
                    {#each group.entries as entry (entry.uuid)}
                      <button
                        class="audit-row"
                        type="button"
                        onclick={() => pickEntry(entry.uuid)}
                      >
                        <span class="audit-row__main"
                          ><strong>{entry.title || "(sans titre)"}</strong
                          ><span>{entryLabel(entry)}</span></span
                        >
                      </button>
                    {/each}
                  </div>
                {/each}
              {/if}
            </div>

            <div class="audit-block">
              <h4>Mots de passe anciens ({auditReport.old.length})</h4>
              {#if auditReport.old.length === 0}
                <p class="panel-note">
                  Aucun mot de passe de plus de 180 jours.
                </p>
              {:else}
                {#each auditReport.old as entry (entry.uuid)}
                  <button
                    class="audit-row"
                    type="button"
                    onclick={() => pickEntry(entry.uuid)}
                  >
                    <span class="audit-row__main"
                      ><strong>{entry.title || "(sans titre)"}</strong
                      ><span>{entryLabel(entry)}</span></span
                    >
                  </button>
                {/each}
              {/if}
            </div>

            <p class="panel-note">
              Vérification des fuites en ligne (Have I Been Pwned, k-anonymity)
              non activée : Crypte ne fait aucune requête réseau. Elle est
              prévue en option explicite pour une version ultérieure.
            </p>
          {/if}
        </div>
      {/if}
    </div>

    <div class="dialog__actions">
      <button class="btn btn--tonal" type="button" onclick={onclose}>
        Fermer
      </button>
    </div>
  </div>
</div>

<style>
  .settings-dialog {
    width: min(760px, calc(100vw - 32px));
  }

  .tabs {
    display: flex;
    gap: 4px;
    padding: 0 24px 10px;
    overflow-x: auto;
    border-bottom: 1px solid var(--app-border-soft);
    scrollbar-width: none;
  }

  .tab {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex: none;
    min-height: 38px;
    padding: 0 12px;
    border-radius: var(--radius-md);
    color: var(--on-surface-variant);
    font-size: 13px;
    font-weight: 600;
  }

  .tab:hover {
    background: var(--app-hover);
    color: var(--on-surface);
  }

  .tab.is-active {
    background: var(--md-sys-color-primary-container);
    color: var(--on-primary-container);
  }

  .settings-body {
    padding-top: 14px;
  }

  .panel {
    display: grid;
    gap: 12px;
    padding: 14px;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-md);
    background: var(--surface-container-low);
  }

  .panel-title {
    font-size: 14px;
    font-weight: 700;
  }

  .panel-note {
    margin-top: 4px;
    color: var(--on-surface-variant);
    font-size: 12px;
    line-height: 1.55;
  }

  .panel-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
  }

  .button-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .keyfile-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .keyfile-row input {
    flex: 1;
    min-width: 0;
  }

  .notice {
    padding: 9px 12px;
    border-radius: var(--radius-sm);
    font-size: 12.5px;
    line-height: 1.45;
  }

  .notice--ok {
    background: var(--md-sys-color-success-container);
    color: var(--md-sys-color-on-success-container);
  }

  .preline {
    white-space: pre-line;
  }

  .audit-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }

  .audit-stats {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(98px, 1fr));
    gap: 8px;
  }

  .stat {
    display: grid;
    gap: 2px;
    padding: 10px 12px;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-sm);
    background: var(--app-card);
  }

  .stat strong {
    font-size: 20px;
    line-height: 1.1;
  }

  .stat span {
    color: var(--on-surface-variant);
    font-size: 11px;
    font-weight: 600;
  }

  .stat--danger strong {
    color: var(--md-sys-color-error);
  }

  .stat--warn strong {
    color: var(--md-sys-color-warning);
  }

  .audit-block {
    display: grid;
    gap: 6px;
  }

  .audit-block h4 {
    color: var(--on-surface-variant);
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.02em;
  }

  .reused-group {
    display: grid;
    gap: 4px;
    padding: 8px;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-sm);
    background: var(--app-card);
  }

  .audit-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    width: 100%;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--app-card);
    color: var(--on-surface);
    text-align: left;
  }

  .audit-row:hover {
    background: var(--app-hover);
  }

  .audit-row__main {
    display: grid;
    gap: 1px;
    min-width: 0;
  }

  .audit-row__main strong {
    overflow: hidden;
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .audit-row__main span {
    overflow: hidden;
    color: var(--on-surface-variant);
    font-size: 11.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .badge {
    flex: none;
    padding: 3px 8px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 700;
    white-space: nowrap;
  }

  .badge--danger {
    background: var(--md-sys-color-error-container);
    color: var(--md-sys-color-on-error-container);
  }

  .badge--warn {
    background: var(--md-sys-color-warning-container);
    color: var(--md-sys-color-on-warning-container);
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
