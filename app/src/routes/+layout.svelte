<script lang="ts">
  import "../app.css";
  import { initTheme } from "$lib/theme";
  import type { Snippet } from "svelte";

  initTheme();

  let { children }: { children: Snippet } = $props();
</script>

{@render children()}
