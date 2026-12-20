<script lang="ts">
  import type { TotpStatus } from "#lib/types.ts";
  import Icon from "../Icon.svelte";
  import type { CopiedState, CopyHandler } from "./types.ts";

  let {
    totp,
    totpError,
    copied,
    oncopy,
  }: {
    totp: TotpStatus | null;
    totpError: string;
    copied: CopiedState;
    oncopy: CopyHandler;
  } = $props();
</script>

<section class="detail-section" aria-label="Code à usage unique">
  <h3 class="section-title">TOTP</h3>
  <div class="cred-panel">
    {#if totpError}
      <div class="cred-row">
        <span class="cred-row__label">Code</span>
        <div class="cred-row__value">
          <span class="cred-row__text cred-none">{totpError}</span>
        </div>
      </div>
    {:else if totp}
      <div class="cred-row">
        <span class="cred-row__label">Libellé</span>
        <div class="cred-row__value">
          <span class="cred-row__text">{totp.label}</span>
        </div>
      </div>
      <div class="cred-row">
        <span class="cred-row__label">Code</span>
        <div class="cred-row__value">
          <span class="cred-row__text mono totp-code"
            >{totp.code.slice(0, Math.ceil(totp.digits / 2))}&thinsp;{totp.code.slice(
              Math.ceil(totp.digits / 2),
            )}</span
          >
          <div class="cred-row__actions">
            <button
              class="icon-btn"
              type="button"
              title="Copier le code TOTP"
              aria-label="Copier le code TOTP"
              onclick={() => oncopy(totp?.code ?? "", "otp")}
            >
              <Icon
                name={copied === "otp" ? "check" : "content_copy"}
                class="icon--sm"
              />
            </button>
          </div>
        </div>
      </div>
      <div class="cred-row">
        <span class="cred-row__label">Valide encore</span>
        <div class="cred-row__value">
          <progress
            class="totp-progress"
            max={totp.period}
            value={totp.valid_for}
            aria-label="Temps restant avant le prochain code"
            aria-valuetext="{totp.valid_for} secondes restantes"
          ></progress>
          <span class="cred-row__text mono">{totp.valid_for} s</span>
        </div>
      </div>
    {:else}
      <div class="cred-row">
        <span class="cred-row__label">Code</span>
        <div class="cred-row__value">
          <span class="cred-row__text cred-none">Calcul du code…</span>
        </div>
      </div>
    {/if}
  </div>
</section>

<style>
  .totp-progress {
    flex: 1;
    height: 6px;
    accent-color: var(--md-sys-color-primary);
  }

  .totp-code {
    font-size: 18px;
    font-weight: 700;
    letter-spacing: 0.08em;
  }
</style>
