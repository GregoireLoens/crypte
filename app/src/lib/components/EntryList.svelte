<script lang="ts">
  import type { EntryInfo } from "$lib/types";
  import Icon from "./Icon.svelte";

  let {
    entries,
    selected,
    onselect,
  }: {
    entries: EntryInfo[];
    selected: string | null;
    onselect: (uuid: string) => void;
  } = $props();

  function onDragStart(event: DragEvent, uuid: string) {
    event.dataTransfer?.setData("text/plain", uuid);
    if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
  }
</script>

<nav class="app-items">
  {#if entries.length === 0}
    <div class="empty-state">
      <Icon name="info" />
      <div>
        <strong>Aucune entrée</strong>
        <span>Créez-en une nouvelle pour commencer.</span>
      </div>
    </div>
  {/if}
  {#each entries as entry, i (entry.uuid)}
    <button
      class="app-item"
      class:active={entry.uuid === selected}
      draggable={true}
      title="Glisser vers un dossier pour déplacer"
      ondragstart={(e) => onDragStart(e, entry.uuid)}
      onclick={() => onselect(entry.uuid)}
    >
      <span class="av av-{i % 4}" aria-hidden="true">
        {(entry.title.trim().charAt(0) || "?").toUpperCase()}
      </span>
      <span class="copy">
        <b>{entry.title || "(sans titre)"}</b>
        <small>{entry.username || entry.group || " "}</small>
      </span>
      {#if entry.group}
        <span class="tag">{(entry.group.split("/").pop() ?? "").toUpperCase()}</span>
      {:else}
        <Icon name="chevron-right" class="flag" />
      {/if}
    </button>
  {/each}
</nav>

<style>
  .app-items {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-height: 0;
    overflow-y: auto;
  }

  .app-item {
    display: grid;
    grid-template-columns: 38px minmax(0, 1fr) auto;
    gap: 10px;
    align-items: center;
    padding: 10px 10px;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--md-sys-color-on-surface);
    text-align: left;
    cursor: grab;
    transition: background-color var(--md-sys-motion-duration-short4) var(--md-sys-motion-easing-standard);
  }

  .app-item:hover {
    background: color-mix(in srgb, var(--md-sys-color-on-surface) 6%, transparent);
  }

  .app-item:active {
    cursor: grabbing;
  }

  .app-item.active {
    background: var(--md-sys-color-secondary-container);
    color: var(--md-sys-color-on-secondary-container);
  }

  .av {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    font-size: 13px;
    font-weight: 600;
  }

  .av-0 {
    background: var(--md-sys-color-primary-container);
    color: var(--md-sys-color-on-primary-container);
  }

  .av-1 {
    background: var(--md-sys-color-secondary-container);
    color: var(--md-sys-color-on-secondary-container);
  }

  .av-2 {
    background: var(--md-sys-color-tertiary-container);
    color: var(--md-sys-color-on-tertiary-container);
  }

  .av-3 {
    background: var(--md-sys-color-surface-container-highest);
    color: var(--md-sys-color-on-surface);
  }

  .app-item.active .av {
    background: var(--md-sys-color-surface-container-lowest);
    color: var(--md-sys-color-primary);
  }

  .copy {
    min-width: 0;
  }

  .copy b {
    display: block;
    overflow: hidden;
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .copy small {
    display: block;
    overflow: hidden;
    font-size: 11px;
    opacity: 0.75;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .tag {
    max-width: 96px;
    padding: 3px 8px;
    overflow: hidden;
    border-radius: 999px;
    background: var(--md-sys-color-surface-container-high);
    color: var(--md-sys-color-on-surface-variant);
    font-size: 10px;
    font-weight: 500;
    letter-spacing: 0.04em;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .app-item.active .tag {
    background: var(--md-sys-color-surface-container-lowest);
    color: var(--md-sys-color-primary);
  }

  .app-item :global(.flag) {
    font-size: 16px;
    color: var(--md-sys-color-on-surface-variant);
  }

  .empty-state {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 8px 4px;
    padding: 14px;
    border: 1px dashed var(--md-sys-color-outline-variant);
    border-radius: var(--md-sys-shape-corner-small);
    color: var(--md-sys-color-on-surface-variant);
  }

  .empty-state :global(.icon) {
    font-size: 22px;
  }

  .empty-state strong {
    display: block;
    color: var(--md-sys-color-on-surface);
    font-size: 13px;
    font-weight: 500;
  }

  .empty-state span {
    display: block;
    margin-top: 2px;
    font-size: 12px;
  }
</style>
