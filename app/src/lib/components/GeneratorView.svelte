<script lang="ts">
  import { onDestroy } from "svelte";
  import type { EntryInfo, EntryDraft, PasswordOptions } from "#lib/types.ts";
  import * as api from "#lib/api.ts";
  import { errorMessage } from "#lib/errors.ts";
  import { clipboardClearSeconds, copyWithAutoClear } from "#lib/clipboard.ts";
  import Icon from "./Icon.svelte";

  let {
    entries,
    onnotify,
    onapplied,
    initialTarget = "",
  }: {
    entries: EntryInfo[];
    onnotify: (message: string, options?: { icon?: string; error?: boolean }) => void;
    onapplied: (uuid: string) => Promise<void> | void;
    initialTarget?: string;
  } = $props();

  let length = $state(20);
  let upper = $state(true);
  let digits = $state(true);
  let symbols = $state(true);
  let avoid = $state(true);
  let generated = $state("");
  // svelte-ignore state_referenced_locally
  let target = $state(initialTarget);
  let busy = $state(false);
  let destroyed = false;
  let generation = 0;
  let applyGeneration = 0;

  onDestroy(() => {
    destroyed = true;
    generation += 1;
    applyGeneration += 1;
  });

  const options = $derived({
    length,
    lower: true,
    upper,
    digits,
    symbols,
    avoid_ambiguous: avoid,
  });

  const poolSize = $derived.by(() => {
    const lower = avoid ? 25 : 26;
    const upperSet = avoid ? 24 : 26;
    const digitSet = avoid ? 8 : 10;
    const symbolSet = 23;
    return (
      lower +
      (upper ? upperSet : 0) +
      (digits ? digitSet : 0) +
      (symbols ? symbolSet : 0)
    );
  });

  const bits = $derived(
    Math.max(0, Math.round(length * Math.log2(Math.max(1, poolSize)))),
  );
  const score = $derived(
    bits < 45 ? 1 : bits < 60 ? 2 : bits < 80 ? 3 : 4,
  );
  const strength = $derived.by(() => {
    if (score === 4) return { label: "Fort", tone: "ok", icon: "verified_user" };
    if (score === 3) return { label: "Solide", tone: "ok", icon: "check_circle" };
    if (score === 2) return { label: "Moyen", tone: "warn", icon: "warning" };
    return { label: "Faible", tone: "danger", icon: "error" };
  });

  const sortedEntries = $derived(
    [...entries].sort((a, b) => a.title.localeCompare(b.title, "fr")),
  );

  async function regenerate() {
    const request = ++generation;
    try {
      const opts: PasswordOptions = {
        ...options,
      };
      const password = await api.generatePassword(opts);
      if (destroyed || request !== generation) return;
      generated = password;
    } catch (e) {
      if (!destroyed && request === generation) {
        onnotify(errorMessage(e), { icon: "error", error: true });
      }
    }
  }

  $effect(() => {
    // Régénère à chaque changement d'options (les propriétés lues sont suivies).
    void length;
    void upper;
    void digits;
    void symbols;
    void avoid;
    void regenerate();
  });

  $effect(() => {
    if (target && !entries.some((entry) => entry.uuid === target)) {
      target = "";
    }
  });

  async function copy() {
    const password = generated;
    if (!password || destroyed) return;
    try {
      await copyWithAutoClear(password);
      if (destroyed) return;
      onnotify(
        `Mot de passe copié · effacement dans ${clipboardClearSeconds()} s`,
        { icon: "content_copy" },
      );
    } catch {
      if (destroyed) return;
      onnotify("Copie impossible. Sélectionnez le mot de passe manuellement.", {
        icon: "error",
        error: true,
      });
    }
  }

  async function applyToEntry() {
    const entry = entries.find((item) => item.uuid === target);
    const password = generated;
    if (!entry || !password || busy || destroyed) return;
    const request = ++applyGeneration;
    const generationAtStart = generation;
    busy = true;
    try {
      const details = await api.entryGet(entry.uuid);
      if (
        destroyed ||
        request !== applyGeneration ||
        generation !== generationAtStart
      ) {
        return;
      }
      const draft: EntryDraft = {
        title: details.info.title,
        username: details.info.username,
        password,
        url: details.info.url,
        notes: details.notes,
        tags: details.info.tags,
        custom_fields: details.custom_fields,
        otp: details.otp,
        favorite: details.info.favorite,
      };
      await api.entryUpdate(entry.uuid, draft);
      if (destroyed || request !== applyGeneration) return;
      await onapplied(entry.uuid);
      if (destroyed || request !== applyGeneration) return;
      onnotify(`Mot de passe mis à jour pour « ${entry.title} »`, {
        icon: "key",
      });
    } catch (e) {
      if (!destroyed && request === applyGeneration) {
        onnotify(errorMessage(e), { icon: "error", error: true });
      }
    } finally {
      if (!destroyed && request === applyGeneration) busy = false;
    }
  }
</script>

<section class="view view--scroll" aria-labelledby="generator-title">
  <div class="page">
    <div class="page-head">
      <div class="page-head__text">
        <p class="eyebrow">Outil local</p>
        <h2 id="generator-title">Générateur de mots de passe</h2>
        <p class="page-lede">
          Créez un mot de passe unique. Tout est calculé localement sur cet
          appareil, rien n’est envoyé.
        </p>
      </div>
    </div>

    <div class="generator-grid">
      <section class="gen-output" aria-label="Mot de passe généré">
        <div class="gen-output__top">
          <span class="status-pill status-pill--{strength.tone}">
            <Icon name={strength.icon} class="icon--xs" />
            <span>{strength.label}</span>
          </span>
          <span class="gen-entropy">{bits} bits d’entropie</span>
        </div>
        <output class="gen-value" aria-label="Mot de passe généré">{generated}</output>
        <div class="gen-bars" aria-hidden="true">
          {#each [1, 2, 3, 4] as value (value)}
            <span class:is-on={value <= score}></span>
          {/each}
        </div>
        <div class="gen-actions">
          <button class="btn gen-copy-btn" type="button" onclick={copy}>
            <Icon name="content_copy" class="icon--sm" />Copier
          </button>
          <button class="btn gen-regen-btn" type="button" onclick={regenerate}>
            <Icon name="refresh" class="icon--sm" />Régénérer
          </button>
        </div>
      </section>

      <section class="gen-options" aria-labelledby="gen-options-title">
        <h3 id="gen-options-title">Options</h3>
        <div class="range-field">
          <div class="range-field__head">
            <label for="gen-length">Longueur</label>
            <span class="range-value">{length}</span>
          </div>
          <input
            class="range"
            type="range"
            id="gen-length"
            min="8"
            max="48"
            step="1"
            bind:value={length}
            aria-valuetext="{length} caractères"
          />
          <p class="field__hint">
            Entre 8 et 48 caractères. 16 ou plus est recommandé.
          </p>
        </div>
        <div class="option-list">
          <div class="option-row">
            <div>
              <span class="option-row__title" id="gen-upper-label">Majuscules</span
              ><span class="option-row__desc">A–Z</span>
            </div>
            <label class="switch">
              <input
                type="checkbox"
                bind:checked={upper}
                aria-labelledby="gen-upper-label"
              /><span class="switch__track"><span class="switch__thumb"></span></span>
            </label>
          </div>
          <div class="option-row">
            <div>
              <span class="option-row__title" id="gen-digits-label">Chiffres</span
              ><span class="option-row__desc">0–9</span>
            </div>
            <label class="switch">
              <input
                type="checkbox"
                bind:checked={digits}
                aria-labelledby="gen-digits-label"
              /><span class="switch__track"><span class="switch__thumb"></span></span>
            </label>
          </div>
          <div class="option-row">
            <div>
              <span class="option-row__title" id="gen-symbols-label">Symboles</span
              ><span class="option-row__desc">! @ # $ % &amp; …</span>
            </div>
            <label class="switch">
              <input
                type="checkbox"
                bind:checked={symbols}
                aria-labelledby="gen-symbols-label"
              /><span class="switch__track"><span class="switch__thumb"></span></span>
            </label>
          </div>
          <div class="option-row">
            <div>
              <span class="option-row__title" id="gen-avoid-label"
                >Éviter les caractères ambigus</span
              ><span class="option-row__desc">0 O l I 1</span>
            </div>
            <label class="switch">
              <input
                type="checkbox"
                bind:checked={avoid}
                aria-labelledby="gen-avoid-label"
              /><span class="switch__track"><span class="switch__thumb"></span></span>
            </label>
          </div>
        </div>
      </section>

      <section class="gen-apply" aria-labelledby="gen-apply-title">
        <div class="gen-apply__text">
          <h3 id="gen-apply-title">Utiliser ce mot de passe</h3>
          <p>Remplacez le mot de passe d’une entrée existante par celui-ci.</p>
        </div>
        <div class="gen-apply__controls">
          <div class="select-wrap">
            <label class="sr-only" for="gen-target">Entrée à mettre à jour</label>
            <select id="gen-target" class="select" bind:value={target}>
              <option value="">Choisir une entrée…</option>
              {#each sortedEntries as entry (entry.uuid)}
                <option value={entry.uuid}>{entry.title}</option>
              {/each}
            </select>
            <Icon name="expand_more" class="icon--sm select-wrap__icon" />
          </div>
          <button
            class="btn btn--primary"
            type="button"
            disabled={!target || busy}
            onclick={applyToEntry}
          >
            <Icon name="key" class="icon--sm" />Appliquer
          </button>
        </div>
      </section>
    </div>
  </div>
</section>
