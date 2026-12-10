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

    <div class="md-field md-field--outlined">
      <!-- svelte-ignore a11y_autofocus -->
      <input id="f-title" placeholder=" " bind:value={draft.title} autofocus />
      <label for="f-title">Titre *</label>
    </div>

    <div class="md-field md-field--outlined">
      <input id="f-group" placeholder=" " bind:value={group} />
      <label for="f-group">Groupe (chemin, ex. Internet/GitHub)</label>
    </div>

    <div class="md-field md-field--outlined">
      <input id="f-user" placeholder=" " bind:value={draft.username} />
      <label for="f-user">Identifiant</label>
    </div>

    <div class="md-field md-field--outlined pw-field">
      <input id="f-pw" placeholder=" " bind:value={draft.password} />
      <label for="f-pw">Mot de passe</label>
      <span class="trailing">
        <button
          type="button"
          class="icon-btn small"
          title="Générateur de mots de passe"
          aria-label="Générateur de mots de passe"
          aria-expanded={showGen}
          onclick={() => (showGen = !showGen)}
        >
          <Icon name="settings" />
        </button>
      </span>
    </div>

    {#if showGen}
      <div class="gen">
        <div class="gen-options">
          <div class="len">
            <label class="len-label" for="f-len">Longueur : {options.length}</label>
            <input
              id="f-len"
              class="md-slider"
              type="range"
              min="8"
              max="64"
              bind:value={options.length}
            />
          </div>
          <div class="checks">
            <label class="md-check"><input type="checkbox" bind:checked={options.lower} /><span class="box"><Icon name="check" fill /></span>a-z</label>
            <label class="md-check"><input type="checkbox" bind:checked={options.upper} /><span class="box"><Icon name="check" fill /></span>A-Z</label>
            <label class="md-check"><input type="checkbox" bind:checked={options.digits} /><span class="box"><Icon name="check" fill /></span>0-9</label>
            <label class="md-check"><input type="checkbox" bind:checked={options.symbols} /><span class="box"><Icon name="check" fill /></span>!@#</label>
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

    <div class="md-field md-field--outlined">
      <input id="f-url" placeholder=" " bind:value={draft.url} />
      <label for="f-url">URL</label>
    </div>

    <div class="md-field md-field--outlined">
      <textarea id="f-notes" placeholder=" " rows="4" bind:value={draft.notes}></textarea>
      <label for="f-notes">Notes</label>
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
    margin: 0 0 20px;
    font-size: 24px;
    font-weight: 500;
    line-height: 1.25;
  }

  .form-error {
    margin-bottom: 16px;
  }

  .modal .md-field {
    margin-bottom: 14px;
  }

  .pw-field input {
    padding-right: 52px;
  }

  .gen {
    margin: -2px 0 14px;
    padding: 14px;
    border: 1px solid var(--md-sys-color-outline-variant);
    border-radius: var(--md-sys-shape-corner-small);
    background: var(--md-sys-color-surface-container-lowest);
  }

  .gen-options {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .len-label {
    display: block;
    margin-bottom: 2px;
    color: var(--md-sys-color-on-surface-variant);
    font-size: 12px;
  }

  .checks {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 16px;
  }

  .gen-result {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
  }

  .gen-result code {
    flex: 1 1 180px;
    min-width: 0;
    padding: 8px 10px;
    overflow-x: auto;
    border-radius: var(--md-sys-shape-corner-extra-small);
    background: var(--md-sys-color-surface-container-highest);
    color: var(--md-sys-color-on-surface);
    font-family: var(--font-mono);
    font-size: 13px;
    white-space: nowrap;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 24px;
  }

  @media (max-width: 560px) {
    .modal {
      padding: 16px;
    }

    h3 {
      font-size: 20px;
      margin-bottom: 14px;
    }
  }

  @media (max-height: 560px) {
    .modal {
      max-height: 94vh;
    }
  }
</style>
