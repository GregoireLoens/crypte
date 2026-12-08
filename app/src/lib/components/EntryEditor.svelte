<script lang="ts">
  import type { EntryDraft, PasswordOptions } from "$lib/types";
  import { generatePassword } from "$lib/api";
  import { copyWithAutoClear } from "$lib/clipboard";

  let {
    title,
    initialGroup = "",
    initial,
    onSave,
    onClose,
  }: {
    title: string;
    initialGroup?: string;
    initial: EntryDraft;
    onSave: (group: string, draft: EntryDraft) => Promise<void>;
    onClose: () => void;
  } = $props();

  let group = $state(initialGroup);
  let draft = $state<EntryDraft>({ ...initial });
  let error = $state("");
  let busy = $state(false);

  // Générateur
  let showGen = $state(false);
  let options = $state<PasswordOptions>({
    length: 20,
    lower: true,
    upper: true,
    digits: true,
    symbols: true,
  });
  let generated = $state("");

  async function gen() {
    generated = await generatePassword(options);
  }

  function useGenerated() {
    draft.password = generated;
    showGen = false;
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!draft.title.trim()) {
      error = "Le titre est requis.";
      return;
    }
    busy = true;
    error = "";
    try {
      await onSave(group, draft);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="overlay"
  role="dialog"
  aria-modal="true"
  onkeydown={(e) => e.key === "Escape" && onClose()}
  onclick={(e) => e.target === e.currentTarget && onClose()}
  tabindex="-1"
>
  <form class="modal panel" onsubmit={submit}>
    <h3>{title}</h3>

    {#if error}<div class="error-banner">{error}</div>{/if}

    <div class="field">
      <label for="f-title">Titre *</label>
      <!-- svelte-ignore a11y_autofocus -->
      <input id="f-title" bind:value={draft.title} autofocus />
    </div>

    <div class="field">
      <label for="f-group">Groupe (chemin, ex. `Internet/GitHub`)</label>
      <input id="f-group" bind:value={group} placeholder="(racine)" />
    </div>

    <div class="field">
      <label for="f-user">Identifiant</label>
      <input id="f-user" bind:value={draft.username} />
    </div>

    <div class="field">
      <label for="f-pw">Mot de passe</label>
      <div class="pw-row">
        <input id="f-pw" bind:value={draft.password} />
        <button type="button" onclick={() => (showGen = !showGen)}>⚙︎</button>
      </div>
    </div>

    {#if showGen}
      <div class="gen panel">
        <div class="gen-options">
          <div class="len">
            <label for="f-len">Longueur : {options.length}</label>
            <input
              id="f-len"
              type="range"
              min="8"
              max="64"
              bind:value={options.length}
            />
          </div>
          <label class="check"><input type="checkbox" bind:checked={options.lower} /> a-z</label>
          <label class="check"><input type="checkbox" bind:checked={options.upper} /> A-Z</label>
          <label class="check"><input type="checkbox" bind:checked={options.digits} /> 0-9</label>
          <label class="check"><input type="checkbox" bind:checked={options.symbols} /> !@#</label>
          <button type="button" class="primary" onclick={gen}>Générer</button>
        </div>
        {#if generated}
          <div class="gen-result">
            <code>{generated}</code>
            <button type="button" onclick={useGenerated}>Utiliser</button>
            <button type="button" onclick={() => copyWithAutoClear(generated)}>Copier</button>
          </div>
        {/if}
      </div>
    {/if}

    <div class="field">
      <label for="f-url">URL</label>
      <input id="f-url" bind:value={draft.url} />
    </div>

    <div class="field">
      <label for="f-notes">Notes</label>
      <textarea id="f-notes" rows="4" bind:value={draft.notes}></textarea>
    </div>

    <div class="actions">
      <button type="button" class="ghost" onclick={onClose}>Annuler</button>
      <button class="primary" type="submit" disabled={busy}>
        {busy ? "…" : "Enregistrer"}
      </button>
    </div>
  </form>
</div>

<style>
  h3 {
    margin: 0 0 1rem;
  }

  .pw-row {
    display: flex;
    gap: 0.4rem;
  }

  .pw-row button {
    flex-shrink: 0;
  }

  .gen {
    padding: 0.8rem;
    margin-bottom: 0.9rem;
    background: var(--bg);
  }

  .gen-options {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    align-items: center;
  }

  .len {
    display: flex;
    flex-direction: column;
    min-width: 140px;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    font-size: 0.85rem;
    margin: 0;
  }

  .check input {
    width: auto;
  }

  .gen-result {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-top: 0.7rem;
    flex-wrap: wrap;
  }

  .gen-result code {
    flex: 1;
    word-break: break-all;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.6rem;
    margin-top: 0.4rem;
  }
</style>