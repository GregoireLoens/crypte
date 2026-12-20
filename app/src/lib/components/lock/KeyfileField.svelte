<script lang="ts">
  import Icon from "../Icon.svelte";
  import type { LockMode } from "./validation.ts";

  let {
    mode,
    keyfile = $bindable(),
    onPickKeyFile,
    onCreateKeyFile,
  }: {
    mode: LockMode;
    keyfile: string;
    onPickKeyFile: () => void | Promise<void>;
    onCreateKeyFile: () => void | Promise<void>;
  } = $props();

  const keyfileName = $derived(
    keyfile ? (keyfile.split(/[\\/]/).pop() ?? keyfile) : "",
  );
</script>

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
    <button type="button" class="btn btn--text btn--sm" onclick={onPickKeyFile}>
      Choisir…
    </button>
  {/if}
</div>
{#if mode === "create"}
  <button
    type="button"
    class="btn btn--text btn--sm keyfile-generate"
    onclick={onCreateKeyFile}
  >
    <Icon name="key" class="icon--sm" />Générer un fichier clé…
  </button>
{/if}

<style>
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
</style>
