<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { open as openDialog, save } from "@tauri-apps/plugin-dialog";
  import * as api from "#lib/api.ts";
  import { asApiError, errorMessage } from "#lib/errors.ts";
  import LockArtwork from "./lock/LockArtwork.svelte";
  import VaultChooser from "./lock/VaultChooser.svelte";
  import CredentialsForm from "./lock/CredentialsForm.svelte";
  import { validateCredentials, type LockMode } from "./lock/validation.ts";

  let { onUnlocked }: { onUnlocked: () => void } = $props();

  // Clé de persistance du chemin du dernier coffre ouvert (jamais de mot de passe).
  const LAST_VAULT_KEY = "crypte-last-vault";

  let mode = $state<LockMode>("choose");
  let path = $state("");
  // Chemin du dernier coffre mémorisé (chargé au montage), pour pouvoir
  // revenir directement sur son formulaire « Coffre verrouillé ».
  let lastVault = $state<string | null>(null);
  let password = $state("");
  let confirm = $state("");
  let showPassword = $state(false);
  // Fichier clé facultatif (`""` = aucun), combiné au mot de passe s'il y en a un.
  let keyfile = $state("");
  let error = $state("");
  // Erreur « fichier existe déjà » à la création : propose d'ouvrir le coffre.
  let existingVault = $state(false);
  let busy = $state(false);
  let destroyed = false;

  onDestroy(() => {
    destroyed = true;
    password = "";
    confirm = "";
    keyfile = "";
  });

  // Au montage : si un dernier coffre est mémorisé, afficher directement
  // le formulaire « Coffre verrouillé » (comme KeePass), sans repasser
  // par l'écran de choix. Source de vérité : le backend (même fichier en
  // dev et en prod) ; `localStorage` ne sert que de repli/migration, car
  // son origine diffère entre les deux modes.
  onMount(async () => {
    let last: string | null = null;
    try {
      last = await api.lastVaultPath();
    } catch {
      last = null;
    }
    if (destroyed) return;
    if (!last) last = localStorage.getItem(LAST_VAULT_KEY);
    if (last && last.trim() !== "") {
      lastVault = last;
      path = last;
      mode = "open";
    }
    // Fichier clé associé au dernier coffre : présélectionné pour que la
    // simple saisie du mot de passe (ou Entrée) suffise à rouvrir. Associé
    // au coffre (pas au dernier utilisé) : ouvrir un autre coffre plus tard
    // ne fera pas ressurgir ce fichier.
    if (lastVault) await loadKeyfileFor(lastVault);
  });

  // Bouton « Ouvrir un coffre… » de l'écran de choix : si un dernier coffre
  // est mémorisé, on arrive d'abord sur le formulaire « Coffre verrouillé »
  // (avec « Choisir un autre coffre… ») ; sinon, dialogue de sélection direct.
  async function openLast() {
    if (lastVault && lastVault.trim() !== "") {
      path = lastVault;
      mode = "open";
      error = "";
      // Recharge l'association du dernier coffre : le champ a pu être
      // modifié en explorant un autre coffre entre-temps.
      await loadKeyfileFor(lastVault);
    } else {
      pickExisting();
    }
  }

  async function pickExisting() {
    // Ouvre le dialogue natif de sélection de fichier. Utilisé par
    // « Choisir un autre coffre… » et comme repli de openLast() quand aucun
    // coffre n'est mémorisé.
    // Présélectionner le dernier coffre lui-même (le plugin dialogue le
    // met en avant dans son dossier), pas seulement le dossier parent.
    const defaultPath = path || localStorage.getItem(LAST_VAULT_KEY) || "";
    const selected = await openDialog({
      title: "Ouvrir un coffre",
      filters: [{ name: "Coffres KeePass", extensions: ["kdbx"] }],
      multiple: false,
      ...(defaultPath ? { defaultPath } : {}),
    });
    if (destroyed || typeof selected !== "string") return;
    path = selected;
    mode = "open";
    await loadKeyfileFor(selected);
  }

  /**
   * Charge le fichier clé mémorisé pour CE coffre (jamais celui d'un autre
   * coffre) ; le champ est vidé s'il n'y a pas d'association.
   */
  async function loadKeyfileFor(vault: string) {
    keyfile = "";
    try {
      const found = (await api.keyfileForVault(vault)) ?? "";
      // Ignore la réponse si l'utilisateur a changé de coffre entre-temps.
      if (!destroyed && path === vault) keyfile = found;
    } catch {
      /* présélection best effort */
    }
  }

  async function pickNew() {
    const target = await save({
      title: "Créer un coffre",
      defaultPath: "coffre.kdbx",
      filters: [{ name: "Coffres KeePass", extensions: ["kdbx"] }],
    });
    if (destroyed || !target) return;
    path = target;
    // Un coffre neuf n'hérite jamais du fichier clé d'un autre coffre.
    keyfile = "";
    mode = "create";
    error = "";
    existingVault = false;
  }

  /** Après un refus « existe déjà » à la création : bascule sur l'ouverture. */
  async function openExistingAfterCreateError() {
    existingVault = false;
    error = "";
    password = "";
    confirm = "";
    mode = "open";
    await loadKeyfileFor(path);
  }

  // -- Fichier clé ----------------------------------------------------------
  // Le coffre peut être protégé par mot de passe, par fichier clé, ou par les
  // deux (composition KeePass). Le mot de passe devient alors facultatif.

  /** Choisit un fichier clé existant et vérifie qu'il est lisible. */
  async function pickKeyFile() {
    // KeePass accepte *n'importe quel* fichier comme fichier clé : le filtre
    // « Tous les fichiers » est donc indispensable (sinon un fichier clé
    // exotique — image, PDF… — reste invisible dans le dialogue).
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
      ...(keyfile ? { defaultPath: keyfile } : {}),
    });
    if (destroyed || typeof selected !== "string") return;
    await setKeyFile(selected);
  }

  async function setKeyFile(selected: string) {
    try {
      await api.keyfileCheck(selected);
      if (destroyed) return;
      keyfile = selected;
      error = "";
    } catch (e) {
      if (!destroyed) {
        error = `Fichier clé illisible : ${errorMessage(e)}`;
        keyfile = "";
      }
    }
  }

  /** Crée un fichier clé aléatoire puis le sélectionne pour ce coffre. */
  async function createKeyFile() {
    const target = await save({
      title: "Créer un fichier clé",
      // Le coffre s'appelle `coffre.kdbx` → fichier clé `coffre.key`.
      defaultPath: path ? `${path.replace(/\.kdbx$/i, "")}.key` : "coffre.key",
      filters: [{ name: "Fichier clé KeePass", extensions: ["key"] }],
    });
    if (destroyed || !target) return;
    try {
      await api.keyfileGenerate(target);
      if (destroyed) return;
      await setKeyFile(target);
      if (!destroyed) error = "";
    } catch (e) {
      if (!destroyed) error = errorMessage(e);
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (destroyed || busy) return;
    error = "";
    existingVault = false;
    const validationError = validateCredentials({
      mode,
      password,
      confirm,
      keyfile,
    });
    if (validationError) {
      error = validationError;
      return;
    }
    const usesKeyfile = keyfile.trim() !== "";
    busy = true;
    try {
      const selectedKeyfile = usesKeyfile ? keyfile : null;
      if (mode === "create") {
        await api.vaultCreate(path, password, selectedKeyfile);
      } else {
        await api.vaultOpen(path, password, selectedKeyfile);
      }
      if (destroyed) return;
      // Mémoriser le chemin du dernier coffre (uniquement le chemin, pas le mot de passe).
      localStorage.setItem(LAST_VAULT_KEY, path);
      onUnlocked();
    } catch (e) {
      if (!destroyed) {
        const commandError = asApiError(e);
        error = commandError.message;
        if (mode === "create" && commandError.code === "already_exists") {
          existingVault = true;
        }
        password = "";
        confirm = "";
      }
    } finally {
      if (!destroyed) busy = false;
    }
  }

  function resetToChoose() {
    mode = "choose";
    error = "";
    password = "";
    confirm = "";
    keyfile = "";
    showPassword = false;
  }
</script>

<main class="lock-screen">
  <LockArtwork />

  <section class="lock-form-pane">
    {#if mode === "choose"}
      <VaultChooser onOpen={openLast} onCreate={pickNew} />
    {:else}
      <CredentialsForm
        {mode}
        {path}
        bind:password
        bind:confirm
        bind:keyfile
        bind:showPassword
        {error}
        {existingVault}
        {busy}
        onSubmit={submit}
        onPickExisting={pickExisting}
        onOpenExisting={openExistingAfterCreateError}
        onPickKeyFile={pickKeyFile}
        onCreateKeyFile={createKeyFile}
        onReset={resetToChoose}
      />
    {/if}
  </section>
</main>

<style>
  .lock-screen {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: grid;
    grid-template-columns: minmax(0, 0.92fr) minmax(0, 1.08fr);
    overflow-y: auto;
    background: var(--app-list);
  }

  .lock-form-pane {
    display: grid;
    place-items: center;
    min-height: 100%;
    padding: 32px clamp(20px, 5vw, 64px);
  }

  /* Styles communs aux deux formulaires, limités à l'écran de verrouillage.
     Les sélecteurs globaux sont nécessaires car les formulaires sont désormais
     dans des composants enfants ; le préfixe évite toute fuite vers l'application. */
  :global(.lock-screen .lock-form) {
    display: grid;
    gap: 14px;
    width: min(420px, 100%);
  }

  :global(.lock-screen .lock-form__icon) {
    display: grid;
    width: 56px;
    height: 56px;
    place-items: center;
    margin-bottom: 6px;
    border-radius: 18px;
    background: var(--md-sys-color-primary-container);
    color: var(--on-primary-container);
  }

  :global(.lock-screen .lock-form__title) {
    font-size: clamp(28px, 3.4vw, 38px);
    font-weight: 700;
    letter-spacing: -0.035em;
    line-height: 1.1;
  }

  :global(.lock-screen .lock-form__lede) {
    margin-bottom: 6px;
    color: var(--on-surface-variant);
    font-size: 14px;
    line-height: 1.65;
  }

  :global(.lock-screen .lock-actions) {
    display: grid;
    gap: 10px;
    margin-top: 4px;
  }

  :global(.lock-screen .lock-actions--row) {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    margin-top: 10px;
  }

  @media (max-width: 767px) {
    .lock-screen {
      display: block;
    }

    .lock-form-pane {
      min-height: 0;
      padding: 28px max(18px, env(safe-area-inset-left))
        calc(32px + env(safe-area-inset-bottom));
      place-items: start center;
    }

    :global(.lock-screen .lock-form__icon) {
      width: 48px;
      height: 48px;
      border-radius: 15px;
    }

    :global(.lock-screen .lock-form__title) {
      font-size: 27px;
    }

    :global(.lock-screen .lock-actions--row .btn--primary) {
      flex: 1;
    }
  }
</style>
