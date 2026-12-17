<script lang="ts">
  import type { CustomField, EntryDraft, PasswordOptions } from "$lib/types";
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
  // svelte-ignore state_referenced_locally
  let tagsInput = $state((initial.tags ?? []).join(", "));
  // svelte-ignore state_referenced_locally
  let customFields = $state<CustomField[]>(
    (initial.custom_fields ?? []).map((field) => ({ ...field })),
  );
  // svelte-ignore state_referenced_locally
  let otpInput = $state(initial.otp ?? "");
  // svelte-ignore state_referenced_locally
  let favorite = $state(Boolean(initial.favorite));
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
      const tags = tagsInput
        .split(",")
        .map((tag) => tag.trim())
        .filter((tag) => tag.length > 0);
      const cleanedFields = customFields
        .map((field) => ({
          name: field.name.trim(),
          value: field.value,
          protected: Boolean(field.protected),
        }))
        .filter((field) => field.name.length > 0);
      await onSave(group, {
        ...draft,
        tags,
        custom_fields: cleanedFields,
        otp: otpInput.trim(),
        favorite,
      });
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
  aria-labelledby="entry-editor-title"
  onkeydown={(e) => e.key === "Escape" && onClose()}
  onclick={(e) => e.target === e.currentTarget && onClose()}
  tabindex="-1"
>
  <form class="dialog" onsubmit={submit}>
    <div class="dialog__head">
      <div class="dialog__title">
        <p class="eyebrow">Coffre personnel</p>
        <h2 id="entry-editor-title">{title}</h2>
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
          <label for="f-tags">Tags</label>
          <input
            id="f-tags"
            type="text"
            placeholder="dev, pro, banque"
            bind:value={tagsInput}
          />
          <span class="field__hint">Séparés par des virgules.</span>
        </div>

        <div class="field field--full">
          <label for="f-otp">TOTP (URI otpauth://)</label>
          <input
            id="f-otp"
            type="text"
            placeholder="otpauth://totp/Service:compte?secret=..."
            autocomplete="off"
            spellcheck="false"
            bind:value={otpInput}
          />
          <span class="field__hint"
            >Laissez vide si aucun code à usage unique. Compatible
            KeePassXC.</span
          >
        </div>

        <div class="field field--full">
          <div class="custom-head">
            <span class="custom-title">Champs personnalisés</span>
            <button
              type="button"
              class="btn btn--outlined btn--sm"
              onclick={() =>
                (customFields = [
                  ...customFields,
                  { name: "", value: "", protected: false },
                ])}
            >
              <Icon name="plus" class="icon--sm" />Ajouter
            </button>
          </div>
          {#if customFields.length === 0}
            <p class="field__hint">Aucun champ personnalisé.</p>
          {:else}
            <div class="custom-list">
              {#each customFields as _, index (index)}
                <div class="custom-row">
                  <input
                    type="text"
                    placeholder="Nom du champ"
                    aria-label="Nom du champ personnalisé"
                    bind:value={customFields[index].name}
                  />
                  <input
                    type={customFields[index].protected ? "password" : "text"}
                    placeholder="Valeur"
                    aria-label="Valeur du champ personnalisé"
                    bind:value={customFields[index].value}
                  />
                  <label class="md-check custom-protected" title="Valeur protégée">
                    <input
                      type="checkbox"
                      bind:checked={customFields[index].protected}
                    /><span class="box"><Icon name="check" fill /></span>Protégé
                  </label>
                  <button
                    class="icon-btn danger"
                    type="button"
                    title="Supprimer le champ"
                    aria-label="Supprimer le champ personnalisé"
                    onclick={() =>
                      (customFields = customFields.filter(
                        (_, i) => i !== index,
                      ))}
                  >
                    <Icon name="trash" class="icon--sm" />
                  </button>
                </div>
              {/each}
            </div>
          {/if}
        </div>

        <div class="field field--full">
          <label class="md-check">
            <input type="checkbox" bind:checked={favorite} /><span class="box"
              ><Icon name="check" fill /></span
            >Marquer comme favori
          </label>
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
  .custom-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .custom-title {
    color: var(--on-surface-variant);
    font-size: 12px;
    font-weight: 600;
  }

  .custom-list {
    display: grid;
    gap: 8px;
  }

  .custom-row {
    display: grid;
    grid-template-columns: minmax(110px, 1fr) minmax(120px, 1.3fr) auto auto;
    align-items: center;
    gap: 8px;
  }

  .custom-row input:not([type="checkbox"]) {
    min-height: 38px;
    padding: 0 10px;
    border: 1px solid var(--app-control-border);
    border-radius: var(--radius-sm);
    background: var(--app-field);
    color: var(--on-surface);
    font-size: 13px;
  }

  .custom-row input:not([type="checkbox"]):focus-visible {
    border-color: var(--md-sys-color-primary);
    outline: none;
    box-shadow: 0 0 0 3px var(--app-ring);
  }

  .custom-protected {
    font-size: 12px;
    white-space: nowrap;
  }

  @media (max-width: 560px) {
    .custom-row {
      grid-template-columns: 1fr 1fr auto;
    }

    .custom-protected {
      grid-column: 1 / -1;
    }
  }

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
