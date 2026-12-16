<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { SCHEME_EVENT, currentScheme, setScheme } from "$lib/theme";

  let { class: cls = "" }: { class?: string } = $props();

  let scheme = $state(currentScheme());
  const isDark = $derived(scheme === "encre");

  function toggle() {
    const next = isDark ? "calcaire" : "encre";
    scheme = next;
    setScheme(next);
  }

  onMount(() => {
    const sync = () => (scheme = currentScheme());
    window.addEventListener(SCHEME_EVENT, sync);
    return () => window.removeEventListener(SCHEME_EVENT, sync);
  });
</script>

<button
  type="button"
  class="icon-btn scheme-toggle {cls}"
  onclick={toggle}
  aria-label={isDark ? "Passer en thème clair" : "Passer en thème sombre"}
  title={isDark ? "Passer en thème clair" : "Passer en thème sombre"}
>
  <Icon name={isDark ? "light_mode" : "dark_mode"} class="icon--sm" />
</button>
