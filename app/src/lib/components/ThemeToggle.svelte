<script lang="ts">
  import { onMount } from "svelte";
  import { SCHEME_EVENT, currentScheme, setScheme } from "#lib/theme.ts";
  import Icon from "./Icon.svelte";

  let { class: cls = "" }: { class?: string } = $props();
  let scheme = $state(currentScheme());

  function sync() {
    scheme = currentScheme();
  }

  onMount(() => {
    sync();
    window.addEventListener(SCHEME_EVENT, sync);
    return () => window.removeEventListener(SCHEME_EVENT, sync);
  });

  function toggle() {
    setScheme(scheme === "encre" ? "calcaire" : "encre");
    sync();
  }
</script>

<button
  class="icon-btn {cls}"
  type="button"
  aria-label={scheme === "encre"
    ? "Passer en thème clair"
    : "Passer en thème sombre"}
  title="Changer de thème"
  onclick={toggle}
>
  <Icon name={scheme === "encre" ? "light_mode" : "dark_mode"} class="icon--sm" />
</button>
