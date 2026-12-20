<script lang="ts">
  import Icon from "../Icon.svelte";
  import KeyfileField from "./KeyfileField.svelte";
  import type { LockMode } from "./validation.ts";

  let {
    mode,
    path,
    password = $bindable(),
    confirm = $bindable(),
    keyfile = $bindable(),
    showPassword = $bindable(),
    error,
    existingVault,
    busy,
    onSubmit,
    onPickExisting,
    onOpenExisting,
    onPickKeyFile,
    onCreateKeyFile,
    onReset,
  }: {
    mode: LockMode;
    path: string;
    password: string;
    confirm: string;
    keyfile: string;
    showPassword: boolean;
    error: string;
    existingVault: boolean;
    busy: boolean;
    onSubmit: (event: SubmitEvent) => void | Promise<void>;
    onPickExisting: () => void | Promise<void>;
    onOpenExisting: () => void | Promise<void>;
    onPickKeyFile: () => void | Promise<void>;
    onCreateKeyFile: () => void | Promise<void>;
    onReset: () => void;
  } = $props();

  let pwInput = $state<HTMLInputElement | null>(null);
  const vaultFileName = $derived(path.split(/[\\/]/).pop() ?? path);

  // Focus fiable du champ mot de passe dès que le formulaire apparaît,
  // y compris quand le mode passe à « open » depuis onMount.
  $effect(() => {
    if (mode !== "choose") {
      pwInput?.focus();
    }
  });
</script>

<form class="lock-form" onsubmit={onSubmit}>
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
        onclick={onPickExisting}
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
    <div class="form-summary" role="alert">
      <strong>{error}</strong>
    </div>
  {/if}

  {#if existingVault}
    <button
      type="button"
      class="btn btn--text btn--sm open-existing"
      onclick={onOpenExisting}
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

  <KeyfileField
    {mode}
    bind:keyfile
    {onPickKeyFile}
    {onCreateKeyFile}
  />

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
      onclick={onReset}
    >
      ← Retour
    </button>
    <button class="btn btn--primary btn--lg" type="submit" disabled={busy}>
      {busy ? "…" : mode === "create" ? "Créer et ouvrir" : "Déverrouiller"}
    </button>
  </div>
</form>

<style>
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
</style>
