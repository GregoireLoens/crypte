<script lang="ts">
  import type { EntryInfo } from "$lib/types";
  import { domainFromUrl, initials, toneFor } from "$lib/format";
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

<nav class="entry-list" aria-label="Entrées du coffre">
  {#if entries.length === 0}
    <div class="empty-state">
      <span class="empty-state__icon" aria-hidden="true">
        <Icon name="key" class="icon--lg" />
      </span>
      <strong>Aucune entrée</strong>
      <span>Créez-en une nouvelle pour commencer.</span>
    </div>
  {/if}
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
        <span class="entry-name"
          ><span class="entry-name__text"
            >{entry.title || "(sans titre)"}</span
          >{#if entry.favorite}
            <Icon name="star" fill class="icon--xs" />{/if}{#if entry.has_totp}
            <span class="entry-otp">TOTP</span>{/if}</span
        >
        <span class="entry-username"
          >{entry.username ||
            entry.tags.map((tag) => `#${tag}`).join(" ") ||
            entry.group ||
            "Identifiant non renseigné"}</span
        >
      </span>
      <span class="entry-side">
        <span class="entry-domain"
          >{domainFromUrl(entry.url) || entry.group || ""}</span
        >
      </span>
    </button>
  {/each}
</nav>

<style>
  .entry-list {
    display: grid;
    align-content: start;
    gap: 2px;
    flex: 1;
    min-height: 0;
    padding: 2px 10px 16px;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
    scrollbar-color: var(--app-border) transparent;
  }

  .entry-item {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 66px;
    padding: 9px 10px;
    border-radius: var(--radius-md);
    color: var(--on-surface);
    text-align: left;
    cursor: grab;
    transition:
      background-color 0.15s var(--ease),
      color 0.15s var(--ease);
  }

  .entry-item:hover {
    background: var(--app-hover);
  }

  .entry-item:active {
    background: var(--app-pressed);
    cursor: grabbing;
  }

  .entry-item.is-selected {
    background: var(--md-sys-color-primary-container);
    color: var(--on-primary-container);
  }

  .entry-item.is-selected:hover {
    background: var(--md-sys-color-primary-container);
  }

  .entry-badge {
    display: inline-grid;
    width: 42px;
    height: 42px;
    flex: none;
    place-items: center;
    border-radius: 13px;
    font-size: 14px;
    font-weight: 800;
    letter-spacing: -0.01em;
    line-height: 1;
  }

  .entry-item.is-selected .entry-badge {
    box-shadow: 0 0 0 2px var(--app-list);
  }

  .entry-main {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .entry-name {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    font-size: 14px;
    font-weight: 650;
    line-height: 1.3;
  }

  .entry-name__text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .entry-name :global(.icon) {
    flex: none;
    color: var(--md-sys-color-primary);
  }

  .entry-otp {
    flex: none;
    padding: 1px 5px;
    border-radius: 999px;
    background: var(--md-sys-color-primary-container);
    color: var(--on-primary-container);
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.04em;
  }

  .entry-username {
    display: block;
    overflow: hidden;
    color: var(--on-surface-variant);
    font-size: 12px;
    line-height: 1.35;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .entry-item.is-selected .entry-username {
    color: var(--on-primary-container);
    opacity: 0.82;
  }

  .entry-side {
    display: flex;
    flex: none;
    flex-direction: column;
    align-items: flex-end;
    gap: 5px;
    max-width: 120px;
  }

  .entry-domain {
    display: block;
    max-width: 120px;
    overflow: hidden;
    color: var(--on-surface-variant);
    font-family: var(--font-mono);
    font-size: 10.5px;
    line-height: 1.3;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .entry-item.is-selected .entry-domain {
    color: var(--on-primary-container);
    opacity: 0.78;
  }

  .empty-state {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 32px 24px 56px;
    color: var(--on-surface-variant);
    text-align: center;
  }

  .empty-state__icon {
    display: grid;
    width: 56px;
    height: 56px;
    place-items: center;
    margin-bottom: 4px;
    border-radius: 18px;
    background: var(--md-sys-color-primary-container);
    color: var(--on-primary-container);
  }

  .empty-state strong {
    color: var(--on-surface);
    font-size: 15px;
    font-weight: 700;
  }

  .empty-state span:last-child {
    font-size: 13px;
    line-height: 1.5;
  }

  @media (max-width: 1240px) {
    .entry-side {
      display: none;
    }
  }

  @media (max-width: 1080px) {
    .entry-side {
      display: flex;
    }
  }

  @media (max-width: 767px) {
    .entry-list {
      padding: 2px 8px 14px;
    }

    .entry-item {
      min-height: 72px;
    }
  }

  @media (max-width: 420px) {
    .entry-domain {
      display: none;
    }
  }
</style>
