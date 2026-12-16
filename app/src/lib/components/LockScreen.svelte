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
  let showPassword = $state(false);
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
    // met en avant dans son dossier), pas seulement le dossier parent.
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
  <section class="lock-art" aria-label="Crypte">
    <div class="lock-art__top">
      <img
        class="lock-art__logo"
        src="/logo/crypte-horizontal.svg"
        width="174"
        height="58"
        alt="Crypte"
      />
      <SchemeSelect class="lock-art__theme" />
    </div>
    <div class="lock-art__body">
      <p class="lock-art__eyebrow">Gestionnaire de mots de passe local-first</p>
      <h2 class="lock-art__title">Vos secrets restent ici.</h2>
      <p class="lock-art__text">
        Chiffrés, locaux, sous votre contrôle. Votre coffre est un simple
        fichier <span class="mono">.kdbx</span> sur cette machine.
      </p>
    </div>
    <ul class="lock-art__points" aria-label="Principes de Crypte">
      <li><Icon name="shield" class="icon--sm" />Zero-knowledge</li>
      <li><Icon name="computer" class="icon--sm" />Local-first</li>
      <li><Icon name="code" class="icon--sm" />Open source</li>
    </ul>
  </section>

  <section class="lock-form-pane">
    {#if mode === "choose"}
      <div class="lock-form">
        <span class="lock-form__icon" aria-hidden="true">
          <Icon name="lock" />
        </span>
        <p class="eyebrow">Coffre personnel</p>
        <h1 class="lock-form__title">Bienvenue dans Crypte</h1>
        <p class="lock-form__lede">
          Ouvrez un coffre <span class="mono">.kdbx</span> existant ou créez-en
          un nouveau. Vos secrets restent sur cette machine.
        </p>
        <div class="lock-actions">
          <button class="btn btn--primary btn--lg btn--full" onclick={openLast}>
            <Icon name="unlock" class="icon--sm" />Ouvrir un coffre…
          </button>
          <button class="btn btn--outlined btn--lg btn--full" onclick={pickNew}>
            <Icon name="plus" class="icon--sm" />Créer un coffre…
          </button>
        </div>
        <div class="demo-note">
          <Icon name="info" class="icon--sm" />
          <p>
            Compatible KeePass : un fichier <span class="mono">.kdbx</span>
            local, zéro connaissance, aucune donnée envoyée.
          </p>
        </div>
      </div>
    {:else}
      <form class="lock-form" onsubmit={submit}>
        <span class="lock-form__icon" aria-hidden="true">
          <Icon name={mode === "create" ? "add" : "lock"} />
        </span>
        <p class="eyebrow">
          {mode === "create" ? "Nouveau coffre" : "Coffre personnel"}
        </p>
        <h1 class="lock-form__title">
          {mode === "create"
            ? "Créez votre coffre"
            : "Déverrouillez votre coffre"}
        </h1>
        {#if mode === "open"}
          <p class="lock-form__lede">
            Saisissez votre mot de passe maître pour retrouver vos entrées. Il
            ne quitte jamais cet appareil.
          </p>
          <div class="lock-vault-card">
            <span class="lock-vault-card__icon" aria-hidden="true">
              <Icon name="lock" class="icon--sm" />
            </span>
            <div class="lock-vault-card__text">
              <span class="lock-vault-card__label">Coffre précédent</span>
              <strong class="mono vault-name" title={path}
                >{vaultFileName}</strong
              >
              <span class="muted mono filepath" title={path}>{path}</span>
            </div>
            <button
              type="button"
              class="btn btn--text btn--sm"
              onclick={pickExisting}
            >
              Changer…
            </button>
          </div>
        {:else}
          <p class="lock-form__lede">
            Protégez votre coffre par mot de passe, fichier clé, ou les deux.
          </p>
          <p class="muted mono filename" title={path}>{path}</p>
        {/if}

        {#if error}
          <div class="error-banner" role="alert">
            <Icon name="alert" class="icon--sm" />
            <span>{error}</span>
          </div>
        {/if}

        {#if existingVault}
          <button
            type="button"
            class="btn btn--text btn--sm open-existing"
            onclick={openExistingAfterCreateError}
          >
            Ouvrir ce coffre existant…
          </button>
        {/if}

        <div class="field">
          <label for="pw"
            >Mot de passe maître{keyfile ? " (facultatif)" : ""}</label
          >
          <div class="input-affix input-affix--single">
            <input
              id="pw"
              type={showPassword ? "text" : "password"}
              placeholder="Votre mot de passe maître"
              autocomplete="current-password"
              bind:value={password}
              bind:this={pwInput}
            />
            <div class="input-affix__actions">
              <button
                type="button"
                class="icon-btn"
                aria-label={showPassword
                  ? "Masquer le mot de passe"
                  : "Afficher le mot de passe"}
                title={showPassword ? "Masquer" : "Afficher"}
                aria-pressed={showPassword}
                onclick={() => (showPassword = !showPassword)}
              >
                <Icon
                  name={showPassword ? "eye-off" : "eye"}
                  class="icon--sm"
                />
              </button>
            </div>
          </div>
        </div>

        <!-- Fichier clé : facteur facultatif, combinable avec le mot de passe
             (un coffre protégé par fichier clé seul n'a pas de mot de passe). -->
        <div class="keyfile-row">
          <span class="keyfile-row__icon" aria-hidden="true">
            <Icon name="key" class="icon--sm" />
          </span>
          {#if keyfile}
            <span class="keyfile-name mono" title={keyfile}>{keyfileName}</span>
            <button
              type="button"
              class="btn btn--text btn--sm"
              onclick={() => (keyfile = "")}
            >
              Retirer
            </button>
          {:else}
            <span class="keyfile-empty">Aucun fichier clé</span>
            <button type="button" class="btn btn--text btn--sm" onclick={pickKeyFile}>
              Choisir…
            </button>
          {/if}
        </div>
        {#if mode === "create"}
          <button
            type="button"
            class="btn btn--text btn--sm keyfile-generate"
            onclick={createKeyFile}
          >
            <Icon name="key" class="icon--sm" />Générer un fichier clé…
          </button>
        {/if}

        {#if mode === "create"}
          <div class="field">
            <label for="pw2"
              >Confirmation{password
                ? ""
                : keyfile
                  ? " (facultatif)"
                  : ""}</label
            >
            <input
              id="pw2"
              type={showPassword ? "text" : "password"}
              placeholder="Confirmez le mot de passe"
              autocomplete="new-password"
              bind:value={confirm}
            />
          </div>
        {/if}

        <div class="lock-actions lock-actions--row">
          <button
            type="button"
            class="btn btn--text"
            onclick={resetToChoose}
          >
            ← Retour
          </button>
          <button class="btn btn--primary btn--lg" type="submit" disabled={busy}>
            {busy ? "…" : mode === "create" ? "Créer et ouvrir" : "Déverrouiller"}
          </button>
        </div>
      </form>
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

  .lock-art {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 36px;
    min-height: 100%;
    padding: clamp(24px, 4vw, 44px);
    background: var(--app-hero);
    color: var(--app-hero-ink);
  }

  .lock-art__top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .lock-art__logo {
    width: 174px;
    height: auto;
    border-radius: 14px;
    box-shadow: 0 8px 24px rgb(4 14 40 / 0.22);
  }

  .lock-art :global(.lock-art__theme) {
    color: var(--app-hero-ink);
    background: color-mix(in srgb, #ffffff 10%, transparent);
  }

  .lock-art :global(.lock-art__theme:hover) {
    background: color-mix(in srgb, #ffffff 18%, transparent);
    color: #ffffff;
  }

  .lock-art__body {
    display: grid;
    gap: 14px;
    max-width: 460px;
  }

  .lock-art__eyebrow {
    color: var(--app-hero-muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }

  .lock-art__title {
    font-size: clamp(38px, 5vw, 64px);
    font-weight: 700;
    letter-spacing: -0.045em;
    line-height: 1.02;
  }

  .lock-art__text {
    color: var(--app-hero-muted);
    font-size: clamp(14px, 1.4vw, 16px);
    line-height: 1.65;
  }

  .lock-art__text .mono {
    color: var(--app-hero-accent);
  }

  .lock-art__points {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .lock-art__points li {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-height: 36px;
    padding: 0 12px;
    border: 1px solid var(--app-hero-line);
    border-radius: 999px;
    color: var(--app-hero-ink);
    font-size: 12px;
    font-weight: 600;
  }

  .lock-art__points :global(.icon) {
    color: var(--app-hero-accent);
  }

  .lock-form-pane {
    display: grid;
    place-items: center;
    min-height: 100%;
    padding: 32px clamp(20px, 5vw, 64px);
  }

  .lock-form {
    display: grid;
    gap: 14px;
    width: min(420px, 100%);
  }

  .lock-form__icon {
    display: grid;
    width: 56px;
    height: 56px;
    place-items: center;
    margin-bottom: 6px;
    border-radius: 18px;
    background: var(--md-sys-color-primary-container);
    color: var(--on-primary-container);
  }

  .lock-form__title {
    font-size: clamp(28px, 3.4vw, 38px);
    font-weight: 700;
    letter-spacing: -0.035em;
    line-height: 1.1;
  }

  .lock-form__lede {
    margin-bottom: 6px;
    color: var(--on-surface-variant);
    font-size: 14px;
    line-height: 1.65;
  }

  .lock-actions {
    display: grid;
    gap: 10px;
    margin-top: 4px;
  }

  .lock-actions--row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    margin-top: 10px;
  }

  .lock-vault-card {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-md);
    background: var(--surface-container-low);
  }

  .lock-vault-card__icon {
    display: grid;
    width: 32px;
    height: 32px;
    flex: none;
    place-items: center;
    border-radius: 10px;
    background: var(--md-sys-color-primary-container);
    color: var(--on-primary-container);
  }

  .lock-vault-card__text {
    display: grid;
    flex: 1;
    min-width: 0;
    line-height: 1.3;
  }

  .lock-vault-card__label {
    color: var(--on-surface-variant);
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .vault-name {
    overflow: hidden;
    font-size: 13px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .filepath {
    overflow: hidden;
    font-size: 11px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .filename {
    margin-top: -6px;
    font-size: 11.5px;
    word-break: break-all;
  }

  .open-existing {
    justify-self: start;
    margin-top: -8px;
  }

  .keyfile-row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 48px;
    padding: 4px 6px 4px 12px;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-md);
    background: var(--surface-container-low);
    color: var(--on-surface-variant);
    font-size: 13px;
  }

  .keyfile-row__icon {
    display: inline-grid;
    place-items: center;
    color: var(--md-sys-color-primary);
  }

  .keyfile-name {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    color: var(--on-surface);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .keyfile-empty {
    flex: 1 1 auto;
    min-width: 0;
  }

  .keyfile-generate {
    justify-self: start;
    margin-top: -8px;
  }

  .demo-note {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    margin-top: 4px;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: var(--md-sys-color-secondary-container);
    color: var(--md-sys-color-on-secondary-container);
    font-size: 12.5px;
    line-height: 1.55;
  }

  .demo-note :global(.icon) {
    margin-top: 1px;
    color: var(--md-sys-color-secondary);
  }

  .demo-note .mono {
    font-size: 12px;
  }

  @media (max-width: 767px) {
    .lock-screen {
      display: block;
    }

    .lock-art {
      min-height: 0;
      gap: 22px;
      padding: 18px 18px 24px;
    }

    .lock-art__logo {
      width: 140px;
      border-radius: 11px;
    }

    .lock-art__body {
      gap: 8px;
    }

    .lock-art__title {
      font-size: 32px;
    }

    .lock-art__text {
      display: none;
    }

    .lock-art__points {
      gap: 6px;
    }

    .lock-art__points li {
      min-height: 32px;
      padding: 0 10px;
      font-size: 11px;
    }

    .lock-form-pane {
      min-height: 0;
      padding: 28px 18px 32px;
      place-items: start center;
    }

    .lock-form__icon {
      width: 48px;
      height: 48px;
      border-radius: 15px;
    }

    .lock-form__title {
      font-size: 27px;
    }

    .lock-actions--row .btn--primary {
      flex: 1;
    }
  }
</style>
