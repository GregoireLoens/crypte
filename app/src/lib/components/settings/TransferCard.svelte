<script lang="ts">
  import type { TransferFormat } from "#lib/components/settings/model.ts";
  import Icon from "../Icon.svelte";

  let {
    busy,
    message,
    error,
    onexport,
    onimport,
  }: {
    busy: boolean;
    message: string;
    error: string;
    onexport: (format: TransferFormat) => void;
    onimport: (format: TransferFormat) => void;
  } = $props();
</script>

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
      disabled={busy}
      onclick={() => onexport("json")}
    >
      <Icon name="download" class="icon--sm" />Exporter en JSON
    </button>
    <button
      class="btn btn--outlined"
      type="button"
      disabled={busy}
      onclick={() => onexport("csv")}
    >
      <Icon name="download" class="icon--sm" />Exporter en CSV
    </button>
    <button
      class="btn btn--outlined"
      type="button"
      disabled={busy}
      onclick={() => onimport("json")}
    >
      <Icon name="upload" class="icon--sm" />Importer un JSON
    </button>
    <button
      class="btn btn--outlined"
      type="button"
      disabled={busy}
      onclick={() => onimport("csv")}
    >
      <Icon name="upload" class="icon--sm" />Importer un CSV
    </button>
  </div>
  {#if error}
    <div class="form-summary" role="alert">
      <strong class="preline">{error}</strong>
    </div>
  {/if}
  {#if message}
    <p class="field__hint" role="status">{message}</p>
  {/if}
</section>

<style>
  .preline {
    white-space: pre-line;
  }
</style>
