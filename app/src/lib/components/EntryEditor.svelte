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
  let showPassword = $state(false);

  const isNew = $derived(title.toLowerCase().includes("nouvelle"));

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
  <form class="dialog" onsubmit={submit}>
    <div class="dialog__head">
      <div class="dialog__title">
        <p class="eyebrow">Coffre personnel</p>
        <h2>{title}</h2>
        <p>
          {isNew
            ? "Ajoutez un identifiant et un mot de passe à votre coffre."
            : "Mettez à jour les informations de cette entrée."}
        </p>
      </div>
      <button
        type="button"
        class="icon-btn"
        aria-label="Fermer"
        title="Fermer"
        onclick={onClose}
      >
        <Icon name="x" />
      </button>
    </div>

    <div class="dialog__body">
      {#if error}
        <div class="error-banner" role="alert">
          <Icon name="alert" class="icon--sm" />
          <span>{error}</span>
        </div>
      {/if}

      <div class="form-grid">
        <div class="field">
          <label for="f-title">Nom de l’entrée <span class="req">*</span></label>
          <!-- svelte-ignore a11y_autofocus -->
          <input
            id="f-title"
            type="text"
            placeholder="Ex. GitHub"
            bind:value={draft.title}
            autofocus
          />
        </div>

        <div class="field">
          <label for="f-group">Groupe</label>
          <input
            id="f-group"
            type="text"
            placeholder="Ex. Internet/GitHub"
            bind:value={group}
          />
        </div>

        <div class="field">
          <label for="f-user">Identifiant</label>
          <input
            id="f-user"
            type="text"
            placeholder="Ex. camille@crypte.dev"
            bind:value={draft.username}
          />
        </div>

        <div class="field">
          <label for="f-pw">Mot de passe</label>
          <div class="input-affix">
            <input
              id="f-pw"
              type={showPassword ? "text" : "password"}
              placeholder="Saisir ou générer"
              autocomplete="new-password"
              bind:value={draft.password}
            />
            <div class="input-affix__actions">
              <button
                type="button"
                class="icon-btn"
                title={showPassword
                  ? "Masquer le mot de passe"
                  : "Afficher le mot de passe"}
                aria-label={showPassword
                  ? "Masquer le mot de passe"
                  : "Afficher le mot de passe"}
                aria-pressed={showPassword}
                onclick={() => (showPassword = !showPassword)}
              >
                <Icon
                  name={showPassword ? "eye-off" : "eye"}
                  class="icon--sm"
                />
              </button>
              <button
                type="button"
                class="icon-btn"
                title="Générateur de mots de passe"
                aria-label="Générateur de mots de passe"
                aria-expanded={showGen}
                onclick={() => (showGen = !showGen)}
              >
                <Icon name="key" class="icon--sm" />
              </button>
            </div>
          </div>
        </div>

        {#if showGen}
          <div class="gen field--full">
            <div class="gen-options">
              <div class="len">
                <label class="len-label" for="f-len"
                  >Longueur : {options.length}</label
                >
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
                <label class="md-check"
                  ><input type="checkbox" bind:checked={options.lower} /><span
                    class="box"><Icon name="check" fill /></span>a-z</label
                >
                <label class="md-check"
                  ><input type="checkbox" bind:checked={options.upper} /><span
                    class="box"><Icon name="check" fill /></span>A-Z</label
                >
                <label class="md-check"
                  ><input type="checkbox" bind:checked={options.digits} /><span
                    class="box"><Icon name="check" fill /></span>0-9</label
                >
                <label class="md-check"
                  ><input
                    type="checkbox"
                    bind:checked={options.symbols}
                  /><span class="box"><Icon name="check" fill /></span>!@#</label
                >
              </div>
              <div>
                <button type="button" class="btn btn--tonal btn--sm" onclick={gen}>
                  <Icon name="key" class="icon--sm" />Générer
                </button>
              </div>
            </div>
            {#if generated}
              <div class="gen-result">
                <code>{generated}</code>
                <button
                  type="button"
                  class="btn btn--text btn--sm"
                  onclick={useGenerated}>Utiliser</button
                >
                <button
                  type="button"
                  class="btn btn--outlined btn--sm"
                  onclick={() => copyWithAutoClear(generated)}>Copier</button
                >
              </div>
            {/if}
          </div>
        {/if}

        <div class="field field--full">
          <label for="f-url">Site web</label>
          <input
            id="f-url"
            type="text"
            inputmode="url"
            placeholder="https://exemple.fr"
            bind:value={draft.url}
          />
        </div>

        <div class="field field--full">
          <label for="f-notes">Notes</label>
          <textarea
            id="f-notes"
            rows="3"
            placeholder="Une précision utile pour retrouver cette entrée plus tard."
            bind:value={draft.notes}
          ></textarea>
        </div>
      </div>
    </div>

    <div class="dialog__actions">
      <button type="button" class="btn btn--text" onclick={onClose}>
        Annuler
      </button>
      <button class="btn btn--primary" type="submit" disabled={busy}>
        {busy ? "…" : "Enregistrer"}
      </button>
    </div>
  </form>
</div>

<style>
  .gen {
    display: grid;
    gap: 12px;
    padding: 14px;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-md);
    background: var(--surface-container-low);
  }

  .gen-options {
    display: grid;
    gap: 10px;
  }

  .len-label {
    display: block;
    margin-bottom: 2px;
    color: var(--on-surface-variant);
    font-size: 12px;
    font-weight: 600;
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
  }

  .gen-result code {
    flex: 1 1 180px;
    min-width: 0;
    padding: 10px 12px;
    overflow-x: auto;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-sm);
    background: var(--app-card);
    color: var(--on-surface);
    font-family: var(--font-mono);
    font-size: 13px;
    white-space: nowrap;
  }
</style>
