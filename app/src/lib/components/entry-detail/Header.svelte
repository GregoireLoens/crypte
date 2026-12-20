<script lang="ts">
  import type { Snippet } from "svelte";
  import type { EntryDetails } from "#lib/types.ts";
  import Icon from "../Icon.svelte";
  import type { CopyHandler } from "./types.ts";

  let {
    details,
    review = null,
    initial,
    domain,
    href,
    tone,
    menuOpen,
    onback,
    onedit,
    ondelete,
    onfavorite,
    onduplicate,
    ongenerate,
    oncopy,
    onmenutoggle,
    onmenuclose,
    children,
  }: {
    details: EntryDetails;
    review?: { title: string; text: string } | null;
    initial: string;
    domain: string;
    href: string | null;
    tone: number;
    menuOpen: boolean;
    onback?: () => void;
    onedit: () => void;
    ondelete: () => void;
    onfavorite: () => void;
    onduplicate: () => void;
    ongenerate: () => void;
    oncopy: CopyHandler;
    onmenutoggle: () => void;
    onmenuclose: () => void;
    children: Snippet;
  } = $props();

  let moreButton = $state<HTMLButtonElement | null>(null);
  let menuEl = $state<HTMLDivElement | null>(null);

  function handleWindowClick(event: MouseEvent) {
    if (!menuOpen) return;
    const target = event.target as Node | null;
    if (menuEl?.contains(target) || moreButton?.contains(target)) return;
    onmenuclose();
  }

  function runMenuAction(action: () => void) {
    onmenuclose();
    action();
  }

  function menuItems(): HTMLButtonElement[] {
    return menuEl
      ? Array.from(menuEl.querySelectorAll<HTMLButtonElement>('[role="menuitem"]'))
      : [];
  }

  function focusMenuItem(index: number) {
    const items = menuItems();
    if (items.length > 0) items[(index + items.length) % items.length]?.focus();
  }

  function handleMenuKeydown(event: KeyboardEvent) {
    const items = menuItems();
    const current = items.indexOf(document.activeElement as HTMLButtonElement);
    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        focusMenuItem(current < 0 ? 0 : current + 1);
        break;
      case "ArrowUp":
        event.preventDefault();
        focusMenuItem(current < 0 ? items.length - 1 : current - 1);
        break;
      case "Home":
        event.preventDefault();
        focusMenuItem(0);
        break;
      case "End":
        event.preventDefault();
        focusMenuItem(items.length - 1);
        break;
      case "Escape":
        event.preventDefault();
        onmenuclose();
        moreButton?.focus();
        break;
      case "Tab":
        onmenuclose();
        break;
    }
  }

  $effect(() => {
    if (menuOpen) focusMenuItem(0);
  });
</script>

<svelte:window onclick={handleWindowClick} />

<div class="detail-mobilebar">
  <button
    class="icon-btn"
    type="button"
    title="Retour à la liste"
    aria-label="Retour à la liste"
    onclick={onback}
  >
    <Icon name="arrow-left" />
  </button>
  <span class="detail-mobilebar__title">Détail de l’entrée</span>
  <button
    class="icon-btn"
    type="button"
    title="Modifier l’entrée"
    aria-label="Modifier l’entrée"
    onclick={onedit}
  >
    <Icon name="edit" class="icon--sm" />
  </button>
</div>

<div class="detail-content">
  <div class="detail-toolbar">
    <span class="detail-toolbar__label">Détail de l’entrée</span>
    <div class="detail-toolbar__actions">
      <button
        class="icon-btn"
        class:icon-btn--active={details.info.favorite}
        type="button"
        title={details.info.favorite
          ? "Retirer des favoris"
          : "Ajouter aux favoris"}
        aria-label={details.info.favorite
          ? "Retirer des favoris"
          : "Ajouter aux favoris"}
        aria-pressed={details.info.favorite}
        onclick={onfavorite}
      >
        <Icon
          name={details.info.favorite ? "star" : "star_border"}
          fill={details.info.favorite}
          class="icon--sm"
        />
      </button>
      <button
        class="icon-btn"
        type="button"
        title="Modifier l’entrée"
        aria-label="Modifier l’entrée"
        onclick={onedit}
      >
        <Icon name="edit" class="icon--sm" />
      </button>
      <div class="menu-wrap">
        <button
          bind:this={moreButton}
          class="icon-btn"
          type="button"
          aria-haspopup="menu"
          aria-controls="entry-detail-menu"
          aria-expanded={menuOpen}
          aria-label="Plus d’options"
          title="Plus d’options"
          onclick={onmenutoggle}
        >
          <Icon name="more_horiz" class="icon--sm" />
        </button>
        {#if menuOpen}
          <div
            class="menu"
            id="entry-detail-menu"
            role="menu"
            aria-label="Actions de l’entrée"
            tabindex="-1"
            bind:this={menuEl}
            onkeydown={handleMenuKeydown}
          >
            <button
              class="menu__item"
              type="button"
              role="menuitem"
              onclick={() => runMenuAction(onedit)}
            >
              <Icon name="edit" class="icon--sm" />Modifier
            </button>
            <button
              class="menu__item"
              type="button"
              role="menuitem"
              onclick={() => runMenuAction(onduplicate)}
            >
              <Icon name="content_copy" class="icon--sm" />Dupliquer
            </button>
            <div class="menu__sep" role="separator"></div>
            <button
              class="menu__item menu__item--danger"
              type="button"
              role="menuitem"
              onclick={() => runMenuAction(ondelete)}
            >
              <Icon name="delete" class="icon--sm" />Supprimer
            </button>
          </div>
        {/if}
      </div>
    </div>
  </div>

  <div class="detail-hero">
    <span class="detail-badge tone-{tone}" aria-hidden="true">{initial}</span>
    <div class="detail-hero__text">
      <h2 class="detail-title">{details.info.title || "(sans titre)"}</h2>
      {#if href}
        <a
          class="detail-domain"
          href={href}
          target="_blank"
          rel="noopener noreferrer"
          ><span>{domain || details.info.url}</span
          ><Icon name="open_in_new" class="icon--xs" /></a
        >
      {:else if domain}
        <span class="detail-domain">{domain}</span>
      {/if}
    </div>
  </div>

  <div class="detail-tags">
    {#if details.info.group}
      <span class="tag">
        <Icon name="folder" class="icon--xs" />{details.info.group}
      </span>
    {:else}
      <span class="tag"><Icon name="folder" class="icon--xs" />Racine</span>
    {/if}
    {#each details.info.tags as tag (tag)}
      <span class="tag">#{tag}</span>
    {/each}
    {#if details.otp}
      <span class="tag tag--ok"
        ><Icon name="shield" class="icon--xs" />TOTP activé</span
      >
    {:else}
      <span class="tag tag--warn"
        ><Icon name="gpp_maybe" class="icon--xs" />TOTP non configuré</span
      >
    {/if}
    {#if details.info.favorite}
      <span class="tag tag--violet"
        ><Icon name="star" fill class="icon--xs" />Favori</span
      >
    {/if}
  </div>

  <div class="detail-actions">
    <button
      class="btn btn--primary"
      type="button"
      disabled={!details.password}
      onclick={() => oncopy(details.password ?? "", "pw")}
    >
      <Icon name="content_copy" class="icon--sm" /><span class="action-label"
        >Copier le mot de passe</span
      >
    </button>
    <button
      class="btn btn--tonal"
      type="button"
      disabled={!details.info.username}
      onclick={() => oncopy(details.info.username ?? "", "user")}
    >
      <Icon name="person" class="icon--sm" /><span class="action-label"
        >Copier l’identifiant</span
      >
    </button>
    <button class="btn btn--outlined" type="button" onclick={onedit}>
      <Icon name="edit" class="icon--sm" />Modifier
    </button>
  </div>

  {#if review}
    <div class="review-alert" role="note">
      <Icon name="warning" class="icon--sm" />
      <div class="review-alert__text">
        <strong>{review.title}</strong>
        <p>{review.text}</p>
      </div>
      <button class="btn btn--sm" type="button" onclick={ongenerate}>
        <Icon name="auto_awesome" class="icon--sm" />Générer
      </button>
    </div>
  {/if}

  {@render children()}
</div>
