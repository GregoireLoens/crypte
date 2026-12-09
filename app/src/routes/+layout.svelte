<script lang="ts">
  import "../app.css";
  import IconSprite from "$lib/components/IconSprite.svelte";
  import { initTheme } from "$lib/theme";
  import type { Snippet } from "svelte";

  initTheme();

  let { children }: { children: Snippet } = $props();
</script>

<IconSprite />
{@render children()}
