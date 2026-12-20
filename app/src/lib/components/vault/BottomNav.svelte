<script lang="ts">
  import Icon from "#lib/components/Icon.svelte";
  import type { Filter, View } from "#lib/vault/types.ts";

  let {
    view,
    filter,
    onfilter,
    onview,
  }: {
    view: View;
    filter: Filter;
    onfilter: (filter: Filter) => void;
    onview: (view: View) => void;
  } = $props();
</script>

<nav class="bottom-nav" aria-label="Navigation mobile">
  <button
    class="bottom-nav__item"
    class:is-active={view === "vault" && filter !== "favorites"}
    type="button"
    onclick={() => onfilter("all")}
  >
    <Icon name="grid_view" /><span>Coffre</span>
  </button>
  <button
    class="bottom-nav__item"
    class:is-active={view === "vault" && filter === "favorites"}
    type="button"
    onclick={() => onfilter("favorites")}
  >
    <Icon name="star" /><span>Favoris</span>
  </button>
  <button
    class="bottom-nav__item"
    class:is-active={view === "generator"}
    type="button"
    onclick={() => onview("generator")}
  >
    <Icon name="key" /><span>Générateur</span>
  </button>
  <button
    class="bottom-nav__item"
    class:is-active={view === "settings"}
    type="button"
    onclick={() => onview("settings")}
  >
    <Icon name="settings" /><span>Réglages</span>
  </button>
</nav>
