<script lang="ts">
  import type { ThemeScheme } from "#lib/components/settings/model.ts";
  import Icon from "../Icon.svelte";

  let {
    scheme,
    onchoose,
  }: {
    scheme: string;
    onchoose: (scheme: ThemeScheme) => void;
  } = $props();
</script>

<section class="settings-card" aria-labelledby="settings-theme-title">
  <div class="settings-card__head">
    <h2 id="settings-theme-title">Apparence</h2>
    <p>
      Choisissez le thème du coffre. Le logo garde les mêmes couleurs dans
      les deux modes.
    </p>
  </div>
  <div class="theme-choices" role="radiogroup" aria-label="Thème de l’application">
    <label class="theme-option">
      <input
        type="radio"
        name="app-theme"
        value="calcaire"
        checked={scheme === "calcaire"}
        onchange={() => onchoose("calcaire")}
      />
      <span class="theme-preview theme-preview--light" aria-hidden="true">
        <span class="theme-preview__sidebar"></span>
        <span class="theme-preview__body"
          ><span></span><span></span><span></span></span
        >
      </span>
      <span class="theme-option__text"
        ><strong>Clair</strong><small>Vif et lumineux, sur fond calcaire</small></span
      >
      <Icon name="check_circle" class="icon--sm theme-option__check" />
    </label>
    <label class="theme-option">
      <input
        type="radio"
        name="app-theme"
        value="encre"
        checked={scheme === "encre"}
        onchange={() => onchoose("encre")}
      />
      <span class="theme-preview theme-preview--dark" aria-hidden="true">
        <span class="theme-preview__sidebar"></span>
        <span class="theme-preview__body"
          ><span></span><span></span><span></span></span
        >
      </span>
      <span class="theme-option__text"
        ><strong>Sombre</strong><small>Contrasté, sur encre bleu nuit</small></span
      >
      <Icon name="check_circle" class="icon--sm theme-option__check" />
    </label>
  </div>
</section>
