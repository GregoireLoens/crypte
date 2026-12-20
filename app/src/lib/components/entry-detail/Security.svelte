<script lang="ts">
  import { relativeDate } from "#lib/format.ts";
  import type { EntryDetails } from "#lib/types.ts";
  import Icon from "../Icon.svelte";
  import type { PasswordStrengthView } from "./types.ts";

  let {
    details,
    strength,
    error = "",
  }: {
    details: EntryDetails;
    strength: PasswordStrengthView | null;
    error?: string;
  } = $props();
</script>

<section class="detail-section" aria-label="Sécurité">
  <h3 class="section-title">Sécurité</h3>
  {#if strength}
    <div class="strength strength--{strength.tone}">
      <div class="strength__head">
        <span class="strength__label">
          <Icon name={strength.icon} class="icon--sm" />{strength.label}
        </span>
        <span class="strength__meta">{strength.length} caractères</span>
      </div>
      <div
        class="strength__bars"
        role="img"
        aria-label="Robustesse du mot de passe : {strength.label}, {strength.score} sur 4"
      >
        {#each [1, 2, 3, 4] as value (value)}
          <span class:is-on={value <= strength.score}></span>
        {/each}
      </div>
    </div>
  {:else if error}
    <p class="field__hint" role="alert">{error}</p>
  {/if}
  <div class="meta-grid">
    <div class="meta-item">
      <span class="meta-label">TOTP</span>
      <span
        class="meta-value {details.otp ? 'meta-value--ok' : 'meta-value--warn'}"
      >
        <Icon
          name={details.otp ? "check_circle" : "gpp_maybe"}
          class="icon--xs"
        />{details.otp ? "Activé" : "Non configuré"}
      </span>
    </div>
    <div class="meta-item">
      <span class="meta-label">Dernière modification</span>
      <span class="meta-value">
        <Icon name="schedule" class="icon--xs" />{relativeDate(
          details.info.last_modified,
        )}
      </span>
    </div>
    <div class="meta-item">
      <span class="meta-label">Pièces jointes</span>
      <span class="meta-value">
        <Icon name="attach_file" class="icon--xs" />{details.attachments.length}
      </span>
    </div>
  </div>
</section>
