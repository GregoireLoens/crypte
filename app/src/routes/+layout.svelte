<script lang="ts">
  import "../app.css";
  import { initTheme } from "#lib/theme.ts";
  import type { Snippet } from "svelte";

  initTheme();

  let { children }: { children: Snippet } = $props();
</script>

{@render children()}
