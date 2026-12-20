<script lang="ts">
  import { describeAudit } from "#lib/components/settings/format.ts";
  import type { AuditState } from "#lib/types.ts";
  import Icon from "../Icon.svelte";

  let {
    clipboardSeconds = $bindable(),
    autoLockMinutes = $bindable(),
    clearOnLock = $bindable(),
    busy,
    message,
    error,
    auditState,
    onsave,
    onviewreview,
    onauditretry,
    onlocknow,
  }: {
    clipboardSeconds: string;
    autoLockMinutes: string;
    clearOnLock: boolean;
    busy: boolean;
    message: string;
    error: string;
    auditState: AuditState;
    onsave: () => void;
    onviewreview: () => void;
    onauditretry: () => void;
    onlocknow: () => void;
  } = $props();

  const auditDescription = $derived(describeAudit(auditState));
</script>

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
        Verrouille le coffre après une période d’inactivité. Le coffre est
        sauvegardé si nécessaire ; les brouillons non soumis sont abandonnés.
      </p>
    </div>
    <div class="select-wrap">
      <select
        id="autolock"
        class="select"
        bind:value={autoLockMinutes}
        onchange={() => onsave()}
        disabled={busy}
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
        onchange={() => onsave()}
        disabled={busy}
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
        onchange={() => onsave()}
        aria-label="Effacer le presse-papiers au verrouillage"
      /><span class="switch__track"><span class="switch__thumb"></span></span>
    </label>
  </div>
  <div class="setting-row">
    <div class="setting-row__text">
      <span class="setting-row__title">Mots de passe à vérifier</span>
      <p
        class="setting-row__desc"
        role={auditState.status === "error"
          ? "alert"
          : auditState.status === "loading"
            ? "status"
            : undefined}
      >
        {auditDescription}
      </p>
    </div>
    {#if auditState.status === "ready"}
      <button
        class="btn btn--outlined btn--sm"
        type="button"
        onclick={onviewreview}
      >
        <Icon name="shield" class="icon--sm" />Voir
      </button>
    {:else if auditState.status !== "loading"}
      <button
        class="btn btn--outlined btn--sm"
        type="button"
        onclick={onauditretry}
      >
        <Icon name="refresh" class="icon--sm" />{auditState.status === "idle"
          ? "Analyser"
          : "Réessayer"}
      </button>
    {/if}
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
  {#if error}
    <div class="form-summary" role="alert">
      <strong>{error}</strong>
    </div>
  {/if}
  {#if message}
    <p class="field__hint" role="status">{message}</p>
  {/if}
  <p class="field__hint">
    Vérification des fuites en ligne (Have I Been Pwned) non activée :
    Crypte n’effectue aucune requête réseau.
  </p>
</section>
