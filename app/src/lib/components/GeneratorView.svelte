<script lang="ts">
  import { onDestroy } from "svelte";
  import type {
    EntryInfo,
    EntryDraft,
    PasswordOptions,
    PasswordStrength,
  } from "#lib/types.ts";
  import * as api from "#lib/api.ts";
  import { errorMessage } from "#lib/errors.ts";
  import { describePasswordStrength } from "#lib/password.ts";
  import { clipboardClearSeconds, copyWithAutoClear } from "#lib/clipboard.ts";
  import {
    defaultPasswordOptions,
    estimateEntropy,
    hasCharacterSet,
  } from "#lib/generator.ts";
  import Icon from "./Icon.svelte";
  import GeneratorOptions from "./GeneratorOptions.svelte";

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

  let options = $state<PasswordOptions>(defaultPasswordOptions());
  let generated = $state("");
  let strength = $state<PasswordStrength | null>(null);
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

  // Cette estimation décrit les options, jamais le mot de passe réellement généré.
  const estimatedBits = $derived(estimateEntropy(options));
  const strengthView = $derived.by(() => {
    if (!strength) return null;
    return { ...strength, ...describePasswordStrength(strength.score) };
  });

  const sortedEntries = $derived(
    [...entries].sort((a, b) => a.title.localeCompare(b.title, "fr")),
  );

  async function regenerate() {
    const request = ++generation;
    generated = "";
    strength = null;
    if (!hasCharacterSet(options)) return;
    try {
      const opts: PasswordOptions = {
        ...options,
      };
      const password = await api.generatePassword(opts);
      if (destroyed || request !== generation) return;
      generated = password;

      const currentStrength = await api.passwordStrength(password);
      if (destroyed || request !== generation) return;
      strength = currentStrength;
    } catch (e) {
      if (!destroyed && request === generation) {
        onnotify(errorMessage(e), { icon: "error", error: true });
      }
    }
  }

  $effect(() => {
    // Régénère à chaque changement d'options (les propriétés lues sont suivies).
    void options.length;
    void options.lower;
    void options.upper;
    void options.digits;
    void options.symbols;
    void options.avoid_ambiguous;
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
          {#if strengthView}
            <span class="status-pill status-pill--{strengthView.tone}">
              <Icon name={strengthView.icon} class="icon--xs" />
              <span>{strengthView.label}</span>
            </span>
            <span class="gen-entropy">
              {Math.round(strengthView.bits)} bits · score du mot de passe
            </span>
          {:else if generated}
            <span class="gen-entropy">Calcul de la robustesse…</span>
          {/if}
        </div>
        <p class="field__hint">
          Estimation théorique de l’alphabet (options) : {estimatedBits} bits — ne
          détermine pas le score.
        </p>
        <output class="gen-value" aria-label="Mot de passe généré">{generated}</output>
        <div class="gen-bars" aria-hidden="true">
          {#each [1, 2, 3, 4] as value (value)}
            <span class:is-on={value <= (strengthView?.score ?? 0)}></span>
          {/each}
        </div>
        <div class="gen-actions">
          <button
            class="btn gen-copy-btn"
            type="button"
            onclick={copy}
            disabled={!generated}
          >
            <Icon name="content_copy" class="icon--sm" />Copier
          </button>
          <button
            class="btn gen-regen-btn"
            type="button"
            onclick={regenerate}
            disabled={!hasCharacterSet(options)}
          >
            <Icon name="refresh" class="icon--sm" />Régénérer
          </button>
        </div>
      </section>

      <section class="gen-options" aria-labelledby="gen-options-title">
        <h3 id="gen-options-title">Options</h3>
        <GeneratorOptions bind:options showLower={false} />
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
            disabled={!target || !generated || busy}
            onclick={applyToEntry}
          >
            <Icon name="key" class="icon--sm" />Appliquer
          </button>
        </div>
      </section>
    </div>
  </div>
</section>
