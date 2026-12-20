<script lang="ts">
  import type { PasswordOptions } from "#lib/types.ts";
  import {
    PASSWORD_MAX_LENGTH,
    PASSWORD_MIN_LENGTH,
    hasCharacterSet,
  } from "#lib/generator.ts";

  let {
    options = $bindable(),
    showLower = true,
  }: {
    options: PasswordOptions;
    showLower?: boolean;
  } = $props();

  const uid = $props.id();
</script>

<div class="range-field">
  <div class="range-field__head">
    <label for="{uid}-length">Longueur</label>
    <span class="range-value">{options.length}</span>
  </div>
  <input
    class="range"
    type="range"
    id="{uid}-length"
    min={PASSWORD_MIN_LENGTH}
    max={PASSWORD_MAX_LENGTH}
    step="1"
    bind:value={options.length}
    aria-valuetext="{options.length} caractères"
    aria-describedby="{uid}-length-hint"
  />
  <p class="field__hint" id="{uid}-length-hint">
    Entre {PASSWORD_MIN_LENGTH} et {PASSWORD_MAX_LENGTH} caractères. 16 ou plus est recommandé.
  </p>
</div>

<div class="option-list">
  {#if showLower}
    <div class="option-row">
      <div>
        <span class="option-row__title" id="{uid}-lower-label">Minuscules</span>
        <span class="option-row__desc">a–z</span>
      </div>
      <label class="switch">
        <input
          type="checkbox"
          bind:checked={options.lower}
          aria-labelledby="{uid}-lower-label"
        /><span class="switch__track"><span class="switch__thumb"></span></span>
      </label>
    </div>
  {/if}

  <div class="option-row">
    <div>
      <span class="option-row__title" id="{uid}-upper-label">Majuscules</span>
      <span class="option-row__desc">A–Z</span>
    </div>
    <label class="switch">
      <input
        type="checkbox"
        bind:checked={options.upper}
        aria-labelledby="{uid}-upper-label"
      /><span class="switch__track"><span class="switch__thumb"></span></span>
    </label>
  </div>

  <div class="option-row">
    <div>
      <span class="option-row__title" id="{uid}-digits-label">Chiffres</span>
      <span class="option-row__desc">0–9</span>
    </div>
    <label class="switch">
      <input
        type="checkbox"
        bind:checked={options.digits}
        aria-labelledby="{uid}-digits-label"
      /><span class="switch__track"><span class="switch__thumb"></span></span>
    </label>
  </div>

  <div class="option-row">
    <div>
      <span class="option-row__title" id="{uid}-symbols-label">Symboles</span>
      <span class="option-row__desc">! @ # $ % &amp; …</span>
    </div>
    <label class="switch">
      <input
        type="checkbox"
        bind:checked={options.symbols}
        aria-labelledby="{uid}-symbols-label"
      /><span class="switch__track"><span class="switch__thumb"></span></span>
    </label>
  </div>

  <div class="option-row">
    <div>
      <span class="option-row__title" id="{uid}-avoid-label">
        Éviter les caractères ambigus
      </span>
      <span class="option-row__desc">0 O l I 1</span>
    </div>
    <label class="switch">
      <input
        type="checkbox"
        bind:checked={options.avoid_ambiguous}
        aria-labelledby="{uid}-avoid-label"
      /><span class="switch__track"><span class="switch__thumb"></span></span>
    </label>
  </div>
</div>

{#if !hasCharacterSet(options)}
  <p class="field__hint" role="alert">
    Activez au moins un jeu de caractères pour générer un mot de passe.
  </p>
{/if}
