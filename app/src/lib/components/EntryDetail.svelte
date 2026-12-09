<script lang="ts">
  import type { EntryDetails } from "$lib/types";
  import { copyWithAutoClear } from "$lib/clipboard";
  import Icon from "./Icon.svelte";

  let {
    details,
    onedit,
    ondelete,
  }: {
    details: EntryDetails;
    onedit: () => void;
    ondelete: () => void;
  } = $props();

  let showPassword = $state(false);
  let copied = $state("");

  const initial = $derived(
    (details.info.title.trim().charAt(0) || "?").toUpperCase(),
  );

  async function copy(value: string, what: string) {
    await copyWithAutoClear(value);
    copied = what;
    setTimeout(() => (copied = ""), 1500);
  }
</script>

<section class="detail">
  <header class="detail-head">
    <span class="detail-icon" aria-hidden="true">{initial}</span>
    <div class="detail-title">
      <strong>{details.info.title || "(sans titre)"}</strong>
      {#if details.info.group}
        <span>{details.info.group}</span>
      {/if}
    </div>
    <div class="detail-head-actions">
      <button
        class="icon-btn danger"
        title="Supprimer"
        aria-label="Supprimer l’entrée"
        onclick={ondelete}
      >
        <Icon name="trash" />
      </button>
    </div>
  </header>

  <div class="detail-body">
    {#if details.info.username}
      <div class="detail-field">
        <div class="field-copy">
          <span class="field-label">Identifiant</span>
          <span class="field-value" title={details.info.username}>
            {details.info.username}
          </span>
        </div>
        <div class="field-actions">
          <button
            class="icon-btn small"
            title={copied === "user" ? "Copié !" : "Copier l’identifiant"}
            aria-label="Copier l’identifiant"
            onclick={() => copy(details.info.username ?? "", "user")}
          >
            <Icon name={copied === "user" ? "check" : "copy"} />
          </button>
        </div>
      </div>
    {/if}

    <div class="detail-field">
      <div class="field-copy">
        <span class="field-label">Mot de passe</span>
        {#if showPassword}
          <span class="field-value mono" title={details.password ?? ""}>
            {details.password ?? ""}
          </span>
        {:else}
          <span class="field-value mono secret" aria-label="Mot de passe masqué">
            {"•".repeat(Math.min(details.password?.length ?? 0, 24))}
          </span>
        {/if}
      </div>
      <div class="field-actions">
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
      </div>
    </div>

    {#if details.info.url}
      <div class="detail-field">
        <div class="field-copy">
          <span class="field-label">URL</span>
          <span class="field-value mono" title={details.info.url}>{details.info.url}</span>
        </div>
        <div class="field-actions">
          <button
            class="icon-btn small"
            title={copied === "url" ? "Copié !" : "Copier l’URL"}
            aria-label="Copier l’URL"
            onclick={() => copy(details.info.url ?? "", "url")}
          >
            <Icon name={copied === "url" ? "check" : "copy"} />
          </button>
        </div>
      </div>
    {/if}

    {#if details.notes}
      <div class="detail-field">
        <div class="field-copy">
          <span class="field-label">Notes</span>
          <span class="field-value notes-value">{details.notes}</span>
        </div>
      </div>
    {/if}
  </div>

  <div class="detail-actions">
    <button
      class="btn filled compact"
      disabled={!details.password}
      onclick={() => copy(details.password ?? "", "pw")}
    >
      <Icon name={copied === "pw" ? "check" : "copy"} />
      {copied === "pw" ? "Copié (20 s)" : "Copier le mot de passe"}
    </button>
    <button class="btn tonal compact" onclick={onedit}>
      <Icon name="edit" />Modifier
    </button>
    <span class="detail-updated">
      {copied === "pw"
        ? "Presse-papiers effacé automatiquement"
        : (details.info.group ?? "")}
    </span>
  </div>
</section>

<style>
  .detail {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--surface-container-lowest);
  }

  .detail-head {
    display: flex;
    flex: 0 0 auto;
    align-items: flex-start;
    gap: 14px;
    padding: 20px 24px 16px;
    border-bottom: 1px solid var(--outline-variant);
    background: var(--surface);
  }

  .detail-icon {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    flex: 0 0 auto;
    border-radius: var(--radius-md);
    background: var(--primary-container);
    color: var(--on-primary-container);
    font-family: var(--font-display);
    font-size: 26px;
    line-height: 1;
  }

  .detail-title {
    min-width: 0;
  }

  .detail-title strong {
    display: block;
    overflow: hidden;
    font-size: 1.35rem;
    font-weight: 600;
    line-height: 1.15;
    letter-spacing: -0.02em;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .detail-title span {
    display: block;
    margin-top: 4px;
    overflow: hidden;
    color: var(--on-surface-variant);
    font-size: 0.78rem;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .detail-head-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: auto;
  }

  .detail-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 24px 16px;
  }

  .detail-field {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 12px;
    align-items: center;
    padding: 11px 0;
    border-bottom: 1px solid var(--outline-variant);
  }

  .detail-field:last-child {
    border-bottom: 0;
  }

  .field-copy {
    min-width: 0;
  }

  .field-value {
    display: block;
    overflow: hidden;
    font-size: 0.9rem;
    line-height: 1.4;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .field-value.mono {
    font-size: 0.82rem;
  }

  .secret {
    letter-spacing: 0.16em;
  }

  .notes-value {
    white-space: pre-wrap;
    word-break: break-word;
  }

  .field-actions {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .detail-actions {
    display: flex;
    flex: 0 0 auto;
    align-items: center;
    gap: 8px;
    padding: 14px 24px;
    border-top: 1px solid var(--outline-variant);
    background: var(--surface);
  }

  .detail-updated {
    margin-left: auto;
    overflow: hidden;
    color: var(--on-surface-variant);
    font-family: var(--font-mono);
    font-size: 0.62rem;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
