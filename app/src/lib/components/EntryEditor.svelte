<script lang="ts">
  import type { EntryDraft, PasswordOptions } from "$lib/types";
  import { generatePassword } from "$lib/api";
  import { copyWithAutoClear } from "$lib/clipboard";
  import Icon from "./Icon.svelte";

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

  // Valeurs initiales figées à l'ouverture de la modale (remontée à chaque édition).
  // svelte-ignore state_referenced_locally
  let group = $state(initialGroup);
  // svelte-ignore state_referenced_locally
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
    try {
      generated = await generatePassword(options);
      error = "";
    } catch (e) {
      error = String(e);
    }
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

    {#if error}
      <div class="error-banner form-error">
        <Icon name="alert" />
        <span>{error}</span>
      </div>
    {/if}

    <div class="field">
      <label class="field-label" for="f-title">Titre *</label>
      <!-- svelte-ignore a11y_autofocus -->
      <input id="f-title" bind:value={draft.title} autofocus />
    </div>

    <div class="field">
      <label class="field-label" for="f-group">Groupe (chemin, ex. `Internet/GitHub`)</label>
      <input id="f-group" bind:value={group} placeholder="(racine)" />
    </div>

    <div class="field">
      <label class="field-label" for="f-user">Identifiant</label>
      <input id="f-user" bind:value={draft.username} />
    </div>

    <div class="field">
      <label class="field-label" for="f-pw">Mot de passe</label>
      <div class="pw-row">
        <input id="f-pw" bind:value={draft.password} />
        <button
          type="button"
          class="icon-btn"
          title="Générateur de mots de passe"
          aria-label="Générateur de mots de passe"
          aria-expanded={showGen}
          onclick={() => (showGen = !showGen)}
        >
          <Icon name="settings" />
        </button>
      </div>
    </div>

    {#if showGen}
      <div class="gen">
        <div class="gen-options">
          <div class="len">
            <label class="field-label" for="f-len">Longueur : {options.length}</label>
            <input
              id="f-len"
              type="range"
              min="8"
              max="64"
              bind:value={options.length}
            />
          </div>
          <div class="checks">
            <label class="check"><input type="checkbox" bind:checked={options.lower} /> a-z</label>
            <label class="check"><input type="checkbox" bind:checked={options.upper} /> A-Z</label>
            <label class="check"><input type="checkbox" bind:checked={options.digits} /> 0-9</label>
            <label class="check"><input type="checkbox" bind:checked={options.symbols} /> !@#</label>
          </div>
          <div>
            <button type="button" class="btn tonal compact" onclick={gen}>
              <Icon name="key" />Générer
            </button>
          </div>
        </div>
        {#if generated}
          <div class="gen-result">
            <code>{generated}</code>
            <button type="button" class="btn text compact" onclick={useGenerated}>Utiliser</button>
            <button type="button" class="btn outlined compact" onclick={() => copyWithAutoClear(generated)}>Copier</button>
          </div>
        {/if}
      </div>
    {/if}

    <div class="field">
      <label class="field-label" for="f-url">URL</label>
      <input id="f-url" bind:value={draft.url} />
    </div>

    <div class="field">
      <label class="field-label" for="f-notes">Notes</label>
      <textarea id="f-notes" rows="4" bind:value={draft.notes}></textarea>
    </div>

    <div class="actions">
      <button type="button" class="btn text" onclick={onClose}>Annuler</button>
      <button class="btn filled" type="submit" disabled={busy}>
        {busy ? "…" : "Enregistrer"}
      </button>
    </div>
  </form>
</div>

<style>
  h3 {
    margin: 0 0 var(--space-5);
    font-family: var(--font-display);
    font-size: 1.5rem;
    font-weight: 400;
  }

  .form-error {
    margin-bottom: var(--space-4);
  }

  .pw-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .pw-row input {
    flex: 1;
  }

  .gen {
    margin: -4px 0 14px;
    padding: 14px;
    border: 1px solid var(--outline-variant);
    border-radius: var(--radius-sm);
    background: var(--surface-container-low);
  }

  .gen-options {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .len input {
    width: 100%;
  }

  .checks {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 16px;
  }

  .gen-result {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
  }

  .gen-result code {
    flex: 1;
    min-width: 0;
    padding: 8px 10px;
    overflow-x: auto;
    border-radius: var(--radius-sm);
    background: var(--surface-container-highest);
    color: var(--on-surface);
    font-family: var(--font-mono);
    font-size: 0.8rem;
    white-space: nowrap;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 18px;
  }
</style>
