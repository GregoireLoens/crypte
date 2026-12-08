<script lang="ts">
  import type { EntryDetails } from "$lib/types";
  import { copyWithAutoClear } from "$lib/clipboard";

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

  async function copy(value: string, what: string) {
    await copyWithAutoClear(value);
    copied = what;
    setTimeout(() => (copied = ""), 1500);
  }
</script>

<section class="detail panel">
  <header>
    <h2>{details.info.title || "(sans titre)"}</h2>
    <div class="toolbar">
      <button onclick={onedit}>Modifier</button>
      <button class="danger" onclick={ondelete}>Supprimer</button>
    </div>
  </header>

  {#if details.info.group}
    <p class="muted meta">Groupe : {details.info.group}</p>
  {/if}

  <dl>
    {#if details.info.username}
      <dt>Identifiant</dt>
      <dd>
        <code>{details.info.username}</code>
        <button class="ghost" onclick={() => copy(details.info.username ?? "", "user")}>
          {copied === "user" ? "✓" : "Copier"}
        </button>
      </dd>
    {/if}

    <dt>Mot de passe</dt>
    <dd>
      <code>{showPassword ? details.password ?? "" : "•".repeat(Math.min(details.password?.length ?? 0, 24))}</code>
      <button class="ghost" onclick={() => (showPassword = !showPassword)}>
        {showPassword ? "Masquer" : "Afficher"}
      </button>
      {#if details.password}
        <button class="ghost" onclick={() => copy(details.password ?? "", "pw")}>
          {copied === "pw" ? "✓ copié (20 s)" : "Copier"}
        </button>
      {/if}
    </dd>

    {#if details.info.url}
      <dt>URL</dt>
      <dd>
        <code>{details.info.url}</code>
        <button class="ghost" onclick={() => copy(details.info.url ?? "", "url")}>
          {copied === "url" ? "✓" : "Copier"}
        </button>
      </dd>
    {/if}

    {#if details.notes}
      <dt>Notes</dt>
      <dd class="notes">{details.notes}</dd>
    {/if}
  </dl>
</section>

<style>
  .detail {
    padding: 1.4rem;
    overflow-y: auto;
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
  }

  h2 {
    margin: 0;
    font-size: 1.25rem;
    word-break: break-word;
  }

  .toolbar {
    display: flex;
    gap: 0.5rem;
    flex-shrink: 0;
  }

  .meta {
    font-size: 0.82rem;
    margin: 0.3rem 0 1rem;
  }

  dl {
    margin: 0;
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 0.55rem 1rem;
    align-items: baseline;
  }

  dt {
    font-size: 0.8rem;
    color: var(--text-muted);
  }

  dd {
    margin: 0;
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-wrap: wrap;
    min-width: 0;
  }

  code {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.2rem 0.5rem;
    word-break: break-all;
  }

  .notes {
    white-space: pre-wrap;
    word-break: break-word;
  }
</style>