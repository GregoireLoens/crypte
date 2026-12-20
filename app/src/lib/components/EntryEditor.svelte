<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { CustomField, EntryDraft, PasswordOptions } from "#lib/types.ts";
  import { generatePassword } from "#lib/api.ts";
  import { errorMessage } from "#lib/errors.ts";
  import { copyWithAutoClear } from "#lib/clipboard.ts";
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

  let dialogEl = $state<HTMLDialogElement | null>(null);
  // svelte-ignore state_referenced_locally
  let group = $state(initialGroup);
  // svelte-ignore state_referenced_locally
  let draft = $state<EntryDraft>({
    title: initial.title ?? "",
    username: initial.username ?? "",
    password: initial.password ?? "",
    url: initial.url ?? "",
    notes: initial.notes ?? "",
    favorite: initial.favorite ?? false,
  });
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
    avoid_ambiguous: true,
  });
  let generated = $state("");
  let destroyed = false;
  let generation = 0;

  onDestroy(() => {
    destroyed = true;
    generation += 1;
  });

  onMount(() => {
    const el = dialogEl;
    if (!el) return;
    if (typeof el.showModal === "function") {
      try {
        el.showModal();
      } catch {
        el.setAttribute("open", "");
      }
    } else {
      el.setAttribute("open", "");
    }
  });

  function closeDialog() {
    const el = dialogEl;
    if (el && el.open && typeof el.close === "function") {
      el.close();
      return;
    }
    el?.removeAttribute("open");
    onClose();
  }

  function onBackdropClick(event: MouseEvent) {
    if (event.target === dialogEl) closeDialog();
  }

  async function gen() {
    const request = ++generation;
    try {
      const password = await generatePassword(options);
      if (destroyed || request !== generation) return;
      generated = password;
      error = "";
    } catch (e) {
      if (!destroyed && request === generation) error = errorMessage(e);
    }
  }

  function useGenerated() {
    if (destroyed) return;
    draft.password = generated;
    showGen = false;
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (destroyed) return;
    if (!draft.title?.trim()) {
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
      if (!destroyed) error = errorMessage(e);
    } finally {
      if (!destroyed) busy = false;
    }
  }
</script>

<dialog
  bind:this={dialogEl}
  class="dialog"
  aria-labelledby="entry-editor-title"
  onclose={onClose}
  onclick={onBackdropClick}
>
  <form class="dialog__form" onsubmit={submit}>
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
        onclick={closeDialog}
      >
        <Icon name="close" />
      </button>
    </div>

    <div class="dialog__body">
      {#if error}
        <div class="form-summary" role="alert">
          <strong>{error}</strong>
        </div>
      {/if}

      <div class="form-grid">
        <div class="field">
          <label for="f-title"
            >Nom de l’entrée <span class="req" aria-hidden="true">*</span></label
          >
          <!-- svelte-ignore a11y_autofocus -->
          <input
            id="f-title"
            type="text"
            placeholder="Ex. GitHub"
            maxlength="120"
            required
            aria-required="true"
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
            maxlength="160"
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
                  name={showPassword ? "visibility_off" : "visibility"}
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
                <Icon name="auto_awesome" class="icon--sm" />
              </button>
            </div>
          </div>
        </div>

        {#if showGen}
          <div class="gen-sheet field--full">
            <div class="range-field">
              <div class="range-field__head">
                <label for="f-len">Longueur</label>
                <span class="range-value">{options.length}</span>
              </div>
              <input
                id="f-len"
                class="range"
                type="range"
                min="8"
                max="64"
                bind:value={options.length}
              />
            </div>
            <div class="option-list">
              <div class="option-row">
                <div>
                  <span class="option-row__title">Minuscules</span>
                  <span class="option-row__desc">a–z</span>
                </div>
                <label class="switch">
                  <input type="checkbox" bind:checked={options.lower} aria-label="Minuscules" />
                  <span class="switch__track"><span class="switch__thumb"></span></span>
                </label>
              </div>
              <div class="option-row">
                <div>
                  <span class="option-row__title">Majuscules</span>
                  <span class="option-row__desc">A–Z</span>
                </div>
                <label class="switch">
                  <input type="checkbox" bind:checked={options.upper} aria-label="Majuscules" />
                  <span class="switch__track"><span class="switch__thumb"></span></span>
                </label>
              </div>
              <div class="option-row">
                <div>
                  <span class="option-row__title">Chiffres</span>
                  <span class="option-row__desc">0–9</span>
                </div>
                <label class="switch">
                  <input type="checkbox" bind:checked={options.digits} aria-label="Chiffres" />
                  <span class="switch__track"><span class="switch__thumb"></span></span>
                </label>
              </div>
              <div class="option-row">
                <div>
                  <span class="option-row__title">Symboles</span>
                  <span class="option-row__desc">! @ # $ % &amp; …</span>
                </div>
                <label class="switch">
                  <input type="checkbox" bind:checked={options.symbols} aria-label="Symboles" />
                  <span class="switch__track"><span class="switch__thumb"></span></span>
                </label>
              </div>
              <div class="option-row">
                <div>
                  <span class="option-row__title">Éviter les caractères ambigus</span>
                  <span class="option-row__desc">0 O l I 1</span>
                </div>
                <label class="switch">
                  <input
                    type="checkbox"
                    bind:checked={options.avoid_ambiguous}
                    aria-label="Éviter les caractères ambigus"
                  />
                  <span class="switch__track"><span class="switch__thumb"></span></span>
                </label>
              </div>
            </div>
            <div class="gen-actions-row">
              <button type="button" class="btn btn--tonal btn--sm" onclick={gen}>
                <Icon name="refresh" class="icon--sm" />Générer
              </button>
              {#if generated}
                <code class="gen-result">{generated}</code>
                <button
                  type="button"
                  class="btn btn--primary btn--sm"
                  onclick={useGenerated}>Utiliser</button
                >
                <button
                  type="button"
                  class="btn btn--outlined btn--sm"
                  onclick={() => copyWithAutoClear(generated)}>Copier</button
                >
              {/if}
            </div>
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
              <Icon name="add" class="icon--sm" />Ajouter un champ
            </button>
          </div>
          {#if customFields.length === 0}
            <span class="field__hint">Aucun champ personnalisé.</span>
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
                  <label class="switch custom-protected" title="Valeur protégée">
                    <input
                      type="checkbox"
                      bind:checked={customFields[index].protected}
                      aria-label="Valeur protégée"
                    />
                    <span class="switch__track"><span class="switch__thumb"></span></span>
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
                    <Icon name="delete" class="icon--sm" />
                  </button>
                </div>
              {/each}
            </div>
          {/if}
        </div>

        <div class="switch-row field--full">
          <div class="switch-row__text">
            <label class="switch-row__label" id="favorite-label" for="f-favorite"
              >Ajouter aux favoris</label
            >
            <p class="field__hint">Épingle l’entrée dans votre vue Favoris.</p>
          </div>
          <label class="switch">
            <input
              id="f-favorite"
              type="checkbox"
              bind:checked={favorite}
              aria-labelledby="favorite-label"
            /><span class="switch__track"><span class="switch__thumb"></span></span>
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
      <button type="button" class="btn btn--text" onclick={closeDialog}>
        Annuler
      </button>
      <button class="btn btn--primary" type="submit" disabled={busy}>
        {busy ? "…" : isNew ? "Ajouter au coffre" : "Enregistrer"}
      </button>
    </div>
  </form>
</dialog>

<style>
  .gen-sheet {
    display: grid;
    gap: 12px;
    padding: 14px;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-md);
    background: var(--surface-container-low);
  }

  .gen-sheet .range-field {
    padding-bottom: 10px;
  }

  .gen-actions-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .gen-result {
    flex: 1 1 180px;
    min-width: 0;
    padding: 9px 10px;
    overflow-x: auto;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-sm);
    background: var(--app-card);
    color: var(--on-surface);
    font-family: var(--font-mono);
    font-size: 12.5px;
    white-space: nowrap;
  }

  .custom-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .custom-title {
    color: var(--on-surface);
    font-size: 12.5px;
    font-weight: 650;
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
    width: 100%;
    min-width: 0;
    min-height: 40px;
    padding: 0 10px;
    border: 1px solid var(--app-control-border);
    border-radius: var(--radius-md);
    background: var(--app-field);
    color: var(--on-surface);
    font-size: 13px;
  }

  .custom-row input:not([type="checkbox"]):focus-visible {
    outline: 0;
    border-color: var(--md-sys-color-primary);
    box-shadow: 0 0 0 3px var(--app-ring);
  }

  @media (max-width: 560px) {
    .custom-row {
      grid-template-columns: 1fr 1fr auto;
    }

    .custom-protected {
      grid-column: 1 / -1;
    }
  }
</style>
