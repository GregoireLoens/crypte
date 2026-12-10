<script lang="ts">
  import type { EntryDetails } from "$lib/types";
  import { copyWithAutoClear } from "$lib/clipboard";
  import Icon from "./Icon.svelte";

  let {
    details,
    onedit,
    ondelete,
    onback,
  }: {
    details: EntryDetails;
    onedit: () => void;
    ondelete: () => void;
    onback?: () => void;
  } = $props();

  let showPassword = $state(false);
  let copied = $state("");

  const initial = $derived(
    (details.info.title.trim().charAt(0) || "?").toUpperCase(),
  );

  // Estimation simple de force : longueur + diversité des classes.
  const strength = $derived.by(() => {
    const pw = details.password ?? "";
    if (!pw) return null;
    let score = 0;
    if (pw.length >= 8) score++;
    if (pw.length >= 14) score++;
    if (/[a-z]/.test(pw) && /[A-Z]/.test(pw)) score++;
    if (/\d/.test(pw) && /[^A-Za-z0-9]/.test(pw)) score++;
    const labels = ["très faible", "faible", "correcte", "solide", "excellente"];
    return { score: Math.min(score, 4), label: labels[Math.min(score, 4)], length: pw.length };
  });

  const copiedText = $derived(
    copied === "pw"
      ? "Mot de passe copié dans le presse-papiers."
      : copied === "user"
        ? "Identifiant copié dans le presse-papiers."
        : copied === "url"
          ? "URL copiée dans le presse-papiers."
          : "",
  );

  async function copy(value: string, what: string) {
    await copyWithAutoClear(value);
    copied = what;
    setTimeout(() => (copied = ""), 4000);
  }
</script>

<section class="detail">
  <header class="detail-head">
    {#if onback}
      <button
        class="icon-btn back-btn"
        title="Retour à la liste"
        aria-label="Retour à la liste"
        onclick={onback}
      >
        <Icon name="arrow-left" />
      </button>
    {/if}
    <span class="detail-logo" aria-hidden="true">{initial}</span>
    <div class="detail-title">
      <h3>{details.info.title || "(sans titre)"}</h3>
      {#if details.info.group}
        <p>{details.info.group}</p>
      {/if}
    </div>
    <span class="grow"></span>
    <button
      class="icon-btn danger"
      title="Supprimer"
      aria-label="Supprimer l’entrée"
      onclick={ondelete}
    >
      <Icon name="trash" />
    </button>
  </header>

  <div class="detail-actions">
    <button
      class="btn filled"
      disabled={!details.password}
      onclick={() => copy(details.password ?? "", "pw")}
    >
      <Icon name="copy" />Copier le mot de passe
    </button>
    <button class="btn outlined" onclick={onedit}>
      <Icon name="edit" />Modifier
    </button>
  </div>

  <div class="detail-fields">
    {#if details.info.username}
      <div class="md-field has-trailing">
        <input
          id="detail-user"
          readonly
          placeholder=" "
          value={details.info.username}
          aria-label="Identifiant"
          title={details.info.username}
        />
        <label for="detail-user">Identifiant</label>
        <span class="trailing">
          <button
            class="icon-btn small"
            title={copied === "user" ? "Copié !" : "Copier l’identifiant"}
            aria-label="Copier l’identifiant"
            onclick={() => copy(details.info.username ?? "", "user")}
          >
            <Icon name={copied === "user" ? "check" : "copy"} />
          </button>
        </span>
      </div>
    {/if}

    <div class="md-field has-trailing-2">
      <input
        id="detail-pw"
        class="pw-input"
        readonly
        placeholder=" "
        value={showPassword
          ? (details.password ?? "")
          : "•".repeat(Math.min(details.password?.length ?? 0, 24))}
        aria-label={showPassword ? "Mot de passe" : "Mot de passe masqué"}
        title={showPassword ? (details.password ?? "") : undefined}
      />
      <label for="detail-pw">Mot de passe</label>
      <span class="trailing">
        <button
          class="icon-btn small"
          title={showPassword ? "Masquer le mot de passe" : "Afficher le mot de passe"}
          aria-label={showPassword ? "Masquer le mot de passe" : "Afficher le mot de passe"}
          aria-pressed={showPassword}
          onclick={() => (showPassword = !showPassword)}
        >
          <Icon name={showPassword ? "eye-off" : "eye"} />
        </button>
        {#if details.password}
          <button
            class="icon-btn small"
            title={copied === "pw" ? "Copié ! (effacement auto 20 s)" : "Copier le mot de passe"}
            aria-label="Copier le mot de passe"
            onclick={() => copy(details.password ?? "", "pw")}
          >
            <Icon name={copied === "pw" ? "check" : "copy"} />
          </button>
        {/if}
      </span>
    </div>

    {#if details.info.url}
      <div class="md-field has-trailing full">
        <input
          id="detail-url"
          readonly
          placeholder=" "
          value={details.info.url}
          aria-label="URL"
          title={details.info.url}
        />
        <label for="detail-url">Site web</label>
        <span class="trailing">
          <button
            class="icon-btn small"
            title={copied === "url" ? "Copié !" : "Copier l’URL"}
            aria-label="Copier l’URL"
            onclick={() => copy(details.info.url ?? "", "url")}
          >
            <Icon name={copied === "url" ? "check" : "copy"} />
          </button>
        </span>
      </div>
    {/if}

    {#if details.notes}
      <div class="md-field full">
        <textarea id="detail-notes" readonly placeholder=" " rows="3" aria-label="Notes">{details.notes}</textarea>
        <label for="detail-notes">Notes</label>
      </div>
    {/if}
  </div>

  {#if strength}
    <div class="strength">
      <span class="bars" aria-hidden="true">
        {#each [0, 1, 2, 3] as i (i)}
          <i class:on={i < strength.score}></i>
        {/each}
      </span>
      <small>Force : {strength.label} · {strength.length} caractères</small>
    </div>
  {/if}

  {#if details.info.group}
    <div class="chip-row">
      <span class="md-chip is-selected">
        <Icon name="folder" />{details.info.group}
      </span>
    </div>
  {/if}

  <div class="detail-note">
    {#if copied}
      <div class="md-snackbar" role="status">
        <Icon name="check-circle" />
        <span>{copiedText}</span>
        <button class="snack-action" onclick={() => (copied = "")}>Fermer</button>
      </div>
    {/if}
  </div>
</section>

<style>
  .detail {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 18px;
    min-width: 0;
    min-height: 0;
    overflow-y: auto;
    padding: 24px;
    background: var(--md-sys-color-surface);
  }

  .detail-head {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .detail-logo {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    flex: 0 0 auto;
    border-radius: 14px;
    background: var(--md-sys-color-primary-container);
    color: var(--md-sys-color-on-primary-container);
    font-size: 20px;
    font-weight: 600;
  }

  .detail-title {
    min-width: 0;
  }

  .detail-title h3 {
    margin: 0;
    overflow: hidden;
    font-size: 20px;
    font-weight: 500;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .detail-title p {
    margin: 2px 0 0;
    overflow: hidden;
    color: var(--md-sys-color-on-surface-variant);
    font-size: 12px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .grow {
    flex: 1;
  }

  .detail-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .detail-fields {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    width: 100%;
    max-width: 900px;
  }

  .back-btn {
    display: none;
  }

  .detail-fields .full {
    grid-column: 1 / -1;
  }

  .has-trailing input {
    padding-right: 52px;
  }

  .has-trailing-2 input {
    padding-right: 88px;
  }

  .pw-input {
    font-family: var(--font-mono);
    font-size: 13px;
    letter-spacing: 0.05em;
  }

  .strength {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    width: 100%;
    max-width: 900px;
  }

  .strength .bars {
    display: flex;
    flex: 1;
    gap: 4px;
  }

  .strength .bars i {
    height: 6px;
    flex: 1;
    border-radius: 999px;
    background: var(--md-sys-color-secondary-container);
  }

  .strength .bars i.on {
    background: var(--md-sys-color-primary);
  }

  .strength small {
    color: var(--md-sys-color-on-surface-variant);
    font-size: 11px;
  }

  .chip-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .detail-note {
    margin-top: auto;
  }

  .detail-note :global(.md-snackbar) {
    max-width: 100%;
    flex-wrap: wrap;
  }

  @media (max-width: 960px) {
    .detail-fields {
      grid-template-columns: 1fr;
    }
  }

  @media (max-width: 760px) {
    .back-btn {
      display: inline-flex;
    }

    .detail {
      padding: 16px;
      gap: 14px;
    }

    .detail-title h3 {
      font-size: 18px;
    }
  }
</style>
