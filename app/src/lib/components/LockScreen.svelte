<script lang="ts">
  import { onMount } from "svelte";
  import { open as openDialog, save } from "@tauri-apps/plugin-dialog";
  import * as api from "$lib/api";
  import Icon from "./Icon.svelte";
  import SchemeSelect from "./SchemeSelect.svelte";

  let { onUnlocked }: { onUnlocked: () => void } = $props();

  // Clé de persistance du chemin du dernier coffre ouvert (jamais de mot de passe).
  const LAST_VAULT_KEY = "crypte-last-vault";

  let mode = $state<"choose" | "open" | "create">("choose");
  let path = $state("");
  // Chemin du dernier coffre mémorisé (chargé au montage), pour pouvoir
  // revenir directement sur son formulaire « Coffre verrouillé ».
  let lastVault = $state<string | null>(null);
  let password = $state("");
  let confirm = $state("");
  // Fichier clé facultatif (`""` = aucun), combiné au mot de passe s'il y en a un.
  let keyfile = $state("");
  let error = $state("");
  // Erreur « fichier existe déjà » à la création : propose d'ouvrir le coffre.
  let existingVault = $state(false);
  let busy = $state(false);
  let pwInput = $state<HTMLInputElement | null>(null);

  const keyfileName = $derived(
    keyfile ? (keyfile.split(/[\\/]/).pop() ?? keyfile) : "",
  );
  // Seul un fichier clé permet d'ouvrir/créer sans mot de passe.
  const passwordRequired = $derived(keyfile.trim() === "");

  // Focus fiable du champ mot de passe dès que le formulaire apparaît,
  // y compris quand le mode passe à « open » depuis onMount.
  $effect(() => {
    if (mode !== "choose") {
      pwInput?.focus();
    }
  });

  const vaultFileName = $derived(path.split(/[\\/]/).pop() ?? path);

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
    // met en avant dans son dossier), pas seulement son dossier parent.
    const defaultPath = path || localStorage.getItem(LAST_VAULT_KEY) || "";
    const selected = await openDialog({
      title: "Ouvrir un coffre",
      filters: [{ name: "Coffres KeePass", extensions: ["kdbx"] }],
      multiple: false,
      ...(defaultPath ? { defaultPath } : {}),
    });
    if (typeof selected === "string") {
      path = selected;
      mode = "open";
      await loadKeyfileFor(selected);
    }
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
      if (path === vault) keyfile = found;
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
    if (target) {
      path = target;
      // Un coffre neuf n'hérite jamais du fichier clé d'un autre coffre.
      keyfile = "";
      mode = "create";
      error = "";
      existingVault = false;
    }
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
    if (typeof selected === "string") {
      await setKeyFile(selected);
    }
  }

  async function setKeyFile(selected: string) {
    try {
      await api.keyfileCheck(selected);
      keyfile = selected;
      error = "";
    } catch (e) {
      error = `Fichier clé illisible : ${e}`;
      keyfile = "";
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
    if (!target) return;
    try {
      await api.keyfileGenerate(target);
      await setKeyFile(target);
      error = "";
    } catch (e) {
      error = String(e);
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    error = "";
    existingVault = false;
    const usesKeyfile = keyfile.trim() !== "";
    // Les deux facteurs sont facultatifs individuellement, mais il en faut un.
    if (!password && !usesKeyfile) {
      error = "Mot de passe maître ou fichier clé requis.";
      return;
    }
    if (mode === "create" && password !== confirm) {
      error = "Les mots de passe ne correspondent pas.";
      return;
    }
    busy = true;
    try {
      const selectedKeyfile = usesKeyfile ? keyfile : null;
      if (mode === "create") {
        await api.vaultCreate(path, password, selectedKeyfile);
      } else {
        await api.vaultOpen(path, password, selectedKeyfile);
      }
      // Mémoriser le chemin du dernier coffre (uniquement le chemin, pas le mot de passe).
      localStorage.setItem(LAST_VAULT_KEY, path);
      onUnlocked();
    } catch (e) {
      const message = String(e);
      error = message;
      // Le backend remonte l'erreur typée sous forme de message localisé.
      if (mode === "create" && message.includes("existe déjà")) {
        existingVault = true;
      }
      password = "";
      confirm = "";
    } finally {
      busy = false;
    }
  }
</script>

<main class="lock grid-bg">
  <div class="scheme-slot">
    <SchemeSelect />
  </div>

  {#if mode === "choose"}
    <div class="card">
      <svg class="brand-door" viewBox="0 0 64 64" width="54" height="54" aria-hidden="true">
        <defs>
          <mask id="lock-keyhole" maskUnits="userSpaceOnUse" x="0" y="0" width="64" height="64">
            <rect width="64" height="64" fill="#fff" />
            <circle cx="32" cy="32" r="3.5" fill="#000" />
            <path d="M30.2 34h3.6l1 7.1a1.3 1.3 0 0 1-1.3 1.5h-2a1.3 1.3 0 0 1-1.3-1.5Z" fill="#000" />
          </mask>
        </defs>
        <path d="M18 50V30a14 14 0 0 1 28 0v20Z" mask="url(#lock-keyhole)" />
      </svg>
      <h1>Crypte</h1>
      <p class="muted tagline">Gestionnaire de mots de passe local, compatible KeePass.</p>
      <div class="actions">
        <button class="btn filled" onclick={openLast}>
          <Icon name="unlock" />Ouvrir un coffre…
        </button>
        <button class="btn tonal" onclick={pickNew}>Créer un coffre…</button>
      </div>
    </div>
  {:else}
    <form class="card" onsubmit={submit}>
      <h1 class="form-title">{mode === "create" ? "Nouveau coffre" : "Coffre verrouillé"}</h1>
      {#if mode === "open"}
        <!-- Coffre précédemment ouvert, déjà présélectionné : on l'affiche
             en évidence pour qu'il soit clair quel fichier va s'ouvrir. -->
        <p class="prev-label">Coffre précédent</p>
        <p class="mono vault-name" title={path}>{vaultFileName}</p>
        <p class="muted mono filepath" title={path}>{path}</p>
        <button type="button" class="btn text change-vault" onclick={pickExisting}>
          Choisir un autre coffre…
        </button>
      {:else}
        <p class="muted mono filename" title={path}>{path}</p>
      {/if}

      {#if error}
        <div class="error-banner">
          <Icon name="alert" />
          <span>{error}</span>
        </div>
      {/if}

      {#if existingVault}
        <button
          type="button"
          class="btn text change-vault"
          onclick={openExistingAfterCreateError}
        >
          Ouvrir ce coffre existant…
        </button>
      {/if}

      <div class="md-field md-field--outlined">
        <input
          id="pw"
          type="password"
          placeholder=" "
          autocomplete="current-password"
          aria-label="Mot de passe maître"
          bind:value={password}
          bind:this={pwInput}
        />
        <label for="pw"
          >Mot de passe maître{keyfile ? " (facultatif)" : ""}</label
        >
      </div>

      <!-- Fichier clé : facteur facultatif, combinable avec le mot de passe
           (un coffre protégé par fichier clé seul n'a pas de mot de passe). -->
      <div class="keyfile-row">
        <Icon name="key" />
        {#if keyfile}
          <span class="keyfile-name mono" title={keyfile}>{keyfileName}</span>
          <button
            type="button"
            class="btn text compact"
            onclick={() => (keyfile = "")}
          >
            Retirer
          </button>
        {:else}
          <span class="keyfile-empty">Aucun fichier clé</span>
          <button type="button" class="btn text compact" onclick={pickKeyFile}>
            Choisir…
          </button>
        {/if}
      </div>
      {#if mode === "create"}
        <button
          type="button"
          class="btn text compact keyfile-generate"
          onclick={createKeyFile}
        >
          Générer un fichier clé…
        </button>
      {/if}

      {#if mode === "create"}
        <div class="md-field md-field--outlined">
          <input
            id="pw2"
            type="password"
            placeholder=" "
            autocomplete="new-password"
            aria-label="Confirmation"
            bind:value={confirm}
          />
          <label for="pw2"
            >Confirmation{password
              ? ""
              : keyfile
                ? " (facultatif)"
                : ""}</label
          >
        </div>
      {/if}

      <div class="actions">
        <button
          type="button"
          class="btn text"
          onclick={() => {
            mode = "choose";
            error = "";
            password = "";
            confirm = "";
            keyfile = "";
          }}
        >
          ← Retour
        </button>
        <button class="btn filled" type="submit" disabled={busy}>
          {busy ? "…" : mode === "create" ? "Créer et ouvrir" : "Déverrouiller"}
        </button>
      </div>
    </form>
  {/if}
</main>

<style>
  .lock {
    min-height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow-y: auto;
    padding: var(--space-6);
    background-color: var(--md-sys-color-surface-container-low);
  }

  .scheme-slot {
    position: absolute;
    top: 1rem;
    right: 1rem;
  }

  .card {
    width: min(440px, 92vw);
    padding: 28px;
    text-align: center;
    border-radius: var(--md-sys-shape-corner-extra-large);
    background: var(--md-sys-color-surface-container-high);
    color: var(--md-sys-color-on-surface);
    box-shadow: var(--md-sys-elevation-level3);
    --field-label-bg: var(--md-sys-color-surface-container-high);
  }

  .brand-door {
    fill: var(--md-sys-color-primary);
    margin: 4px auto 14px;
  }

  h1 {
    margin: 0 0 8px;
    font-size: 28px;
    font-weight: 500;
    line-height: 1.25;
  }

  .form-title {
    font-size: 24px;
    text-align: left;
    margin-bottom: 6px;
  }

  .tagline {
    margin: 0 0 24px;
    font-size: 14px;
    line-height: 1.5;
  }

  .filename {
    font-size: 12px;
    word-break: break-all;
    margin: 0 0 20px;
    text-align: left;
  }

  .prev-label {
    margin: 0 0 2px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--md-sys-color-primary);
    text-align: left;
  }

  .vault-name {
    margin: 0 0 2px;
    font-size: 17px;
    font-weight: 600;
    word-break: break-all;
    text-align: left;
  }

  .filepath {
    margin: 0 0 4px;
    font-size: 11px;
    word-break: break-all;
    text-align: left;
  }

  .change-vault {
    display: flex;
    justify-content: flex-start;
    margin: 0 0 14px -12px; /* compense le padding horizontal de .btn.text */
  }

  .error-banner {
    margin-bottom: 16px;
    text-align: left;
  }

  .card .md-field {
    margin-bottom: 14px;
    text-align: left;
  }

  /* -- Fichier clé ---------------------------------------------------------- */

  .keyfile-row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    margin: 0 0 4px;
    padding: 0 2px 0 4px;
    border-radius: var(--md-sys-shape-corner-small);
    color: var(--md-sys-color-on-surface-variant);
    font-size: 13px;
  }

  .keyfile-row :global(.icon) {
    font-size: 18px;
    color: var(--md-sys-color-primary);
  }

  .keyfile-name {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
    color: var(--md-sys-color-on-surface);
  }

  .keyfile-empty {
    flex: 1 1 auto;
    text-align: left;
  }

  .keyfile-generate {
    align-self: flex-start;
    margin: -4px 0 10px -12px; /* aligne le bouton texte sur le bord du champ */
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    justify-content: flex-end;
    margin-top: 20px;
  }

  .actions .btn {
    flex: 0 1 auto;
  }

  @media (max-width: 480px) {
    .lock {
      padding: 16px;
    }

    .card {
      padding: 20px;
    }

    h1 {
      font-size: 24px;
    }

    .scheme-slot {
      top: 8px;
      right: 8px;
    }

    .actions .btn {
      flex: 1 1 100%;
    }
  }
</style>
