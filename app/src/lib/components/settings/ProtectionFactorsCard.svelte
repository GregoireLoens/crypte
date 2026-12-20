<script lang="ts">
  import { keyfileName } from "#lib/components/settings/format.ts";
  import type { VaultStatus } from "#lib/types.ts";
  import Icon from "../Icon.svelte";

  let {
    newPassword = $bindable(),
    confirmPassword = $bindable(),
    newKeyfile = $bindable(),
    showNewPassword = $bindable(),
    busy,
    message,
    error,
    vaultStatus,
    onrekey,
    onpickkeyfile,
    oncreatekeyfile,
    onrestorebackup,
  }: {
    newPassword: string;
    confirmPassword: string;
    newKeyfile: string;
    showNewPassword: boolean;
    busy: boolean;
    message: string;
    error: string;
    vaultStatus: VaultStatus | null;
    onrekey: (event?: SubmitEvent) => void;
    onpickkeyfile: () => void;
    oncreatekeyfile: () => void;
    onrestorebackup: () => void;
  } = $props();

  const newKeyfileName = $derived(keyfileName(newKeyfile));
</script>

<section class="settings-card" aria-labelledby="settings-factors-title">
  <div class="settings-card__head">
    <h2 id="settings-factors-title">Facteurs de protection</h2>
    <p>
      Changez le mot de passe maître et/ou le fichier clé. Le coffre est
      re-chiffré atomiquement ; le <code>.bak</code> roulant lié à
      l’ancien facteur est supprimé. Pour les instantanés horodatés,
      Crypte vous demande explicitement de les supprimer ou de les
      conserver.
    </p>
  </div>
  <form class="form-grid" onsubmit={onrekey}>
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
          onclick={onpickkeyfile}
        >
          Choisir…
        </button>
        <button
          class="btn btn--outlined btn--sm"
          type="button"
          onclick={oncreatekeyfile}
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
    {#if error}
      <div class="form-summary field--full" role="alert">
        <strong class="preline">{error}</strong>
      </div>
    {/if}
    {#if message}
      <p class="field__hint field--full" role="status">{message}</p>
    {/if}
    <div class="field--full panel-actions">
      <button class="btn btn--primary" type="submit" disabled={busy}>
        <Icon name="shield-check" class="icon--sm" />Appliquer le nouveau
        facteur
      </button>
      <button
        class="btn btn--outlined"
        type="button"
        disabled={busy || !vaultStatus?.backup_available}
        onclick={onrestorebackup}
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
