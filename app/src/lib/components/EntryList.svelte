<script lang="ts">
  import type { EntryInfo } from "#lib/types.ts";
  import { domainFromUrl, initials, toneFor } from "#lib/format.ts";
  import Icon from "./Icon.svelte";

  let {
    entries,
    selected,
    onselect,
    reviewIds = new Set<string>(),
  }: {
    entries: EntryInfo[];
    selected: string | null;
    onselect: (uuid: string) => void;
    reviewIds?: ReadonlySet<string>;
  } = $props();

  function onDragStart(event: DragEvent, uuid: string) {
    event.dataTransfer?.setData("text/plain", uuid);
    if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
  }
</script>

<nav class="entry-list" aria-label="Entrées du coffre">
  {#each entries as entry (entry.uuid)}
    <button
      class="entry-item"
      class:is-selected={entry.uuid === selected}
      type="button"
      aria-pressed={entry.uuid === selected}
      draggable={true}
      title="Glisser vers un dossier pour déplacer"
      ondragstart={(e) => onDragStart(e, entry.uuid)}
      onclick={() => onselect(entry.uuid)}
    >
      <span
        class="entry-badge tone-{toneFor(entry.uuid || entry.title)}"
        aria-hidden="true">{initials(entry.title)}</span
      >
      <span class="entry-main">
        <span class="entry-name">{entry.title || "(sans titre)"}</span>
        <span class="entry-username"
          >{entry.username || "Identifiant non renseigné"}</span
        >
      </span>
      <span class="entry-side">
        <span class="entry-domain"
          >{domainFromUrl(entry.url) || entry.group || ""}</span
        >
        <span class="entry-flags">
          {#if reviewIds.has(entry.uuid)}
            <span
              class="entry-flag entry-flag--warn"
              aria-hidden="true"
            ><Icon name="warning" class="icon--xs" /></span>
            <span class="sr-only">À vérifier</span>
          {/if}
          {#if entry.favorite}
            <span class="entry-flag entry-flag--fav" aria-hidden="true"
              ><Icon name="star" class="icon--xs" fill /></span
            >
            <span class="sr-only">Favori</span>
          {/if}
          {#if entry.has_totp}
            <span class="entry-flag" aria-hidden="true"
              ><Icon name="shield" class="icon--xs" /></span
            >
            <span class="sr-only">TOTP activé</span>
          {/if}
        </span>
      </span>
    </button>
  {/each}
</nav>
