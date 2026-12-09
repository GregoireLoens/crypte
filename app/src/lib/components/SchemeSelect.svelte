<script lang="ts">
  import Icon from "./Icon.svelte";
  import { SCHEMES, currentScheme, setScheme } from "$lib/theme";

  let scheme = $state(currentScheme());

  function onChange(event: Event) {
    scheme = (event.target as HTMLSelectElement).value;
    setScheme(scheme);
  }
</script>

<label class="scheme-control">
  <span class="scheme-dot" aria-hidden="true"></span>
  <select aria-label="Schéma de couleur" value={scheme} onchange={onChange}>
    <optgroup label="Clair">
      {#each SCHEMES.filter((s) => s.mode === "light") as s (s.id)}
        <option value={s.id}>{s.label}</option>
      {/each}
    </optgroup>
    <optgroup label="Sombre">
      {#each SCHEMES.filter((s) => s.mode === "dark") as s (s.id)}
        <option value={s.id}>{s.label}</option>
      {/each}
    </optgroup>
  </select>
  <Icon name="chevron" />
</label>
