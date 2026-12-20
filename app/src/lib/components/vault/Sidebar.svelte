<script lang="ts">
  import Icon from "#lib/components/Icon.svelte";
  import ThemeToggle from "#lib/components/ThemeToggle.svelte";
  import type { GroupInfo } from "#lib/types.ts";
  import type { Filter, View } from "#lib/vault/types.ts";

  let {
    vaultName,
    vaultPath,
    dirty,
    entriesCount,
    favoritesCount,
    reviewCount,
    groups,
    view,
    filter,
    selectedGroup,
    renamingPath,
    renamingName = $bindable(""),
    creatingGroup,
    creatingDepth,
    newGroupName = $bindable(""),
    dropTarget,
    onfilter,
    onselectgroup,
    onstartcreate,
    oncommitcreate,
    oncancelcreate,
    onstartrename,
    oncommitrename,
    oncancelrename,
    ondeletegroup,
    ondragover,
    ondragleave,
    ondrop,
    onview,
    onlock,
  }: {
    vaultName: string;
    vaultPath: string | undefined;
    dirty: boolean;
    entriesCount: number;
    favoritesCount: number;
    reviewCount: number;
    groups: GroupInfo[];
    view: View;
    filter: Filter;
    selectedGroup: string | null;
    renamingPath: string | null;
    renamingName: string;
    creatingGroup: boolean;
    creatingDepth: number;
    newGroupName: string;
    dropTarget: string | null;
    onfilter: (filter: Filter) => void;
    onselectgroup: (path: string | null) => void;
    onstartcreate: () => void;
    oncommitcreate: () => void | Promise<void>;
    oncancelcreate: () => void;
    onstartrename: (group: GroupInfo) => void;
    oncommitrename: () => void | Promise<void>;
    oncancelrename: () => void;
    ondeletegroup: (group: GroupInfo) => void | Promise<void>;
    ondragover: (event: DragEvent, path: string) => void;
    ondragleave: (path: string) => void;
    ondrop: (event: DragEvent, path: string) => void | Promise<void>;
    onview: (view: View) => void;
    onlock: () => void | Promise<void>;
  } = $props();
</script>

<aside class="sidebar" aria-label="Navigation principale">
  <div class="sidebar__brand">
    <img
      class="brand-mark"
      src="/logo/crypte-icon.svg"
      width="64"
      height="64"
      alt=""
    />
    <div class="brand-copy">
      <span class="brand-name">Crypte</span>
      <span class="brand-sub">Coffre local-first</span>
    </div>
  </div>

  <div class="vault-card">
    <span class="vault-card__icon" aria-hidden="true">
      <Icon name="lock" class="icon--sm" />
    </span>
    <div class="vault-card__text">
      <span class="vault-card__title" title={vaultPath}
        >{vaultName || "Coffre personnel"}</span
      >
      <span class="vault-card__meta"
        >{dirty ? "modifié · local" : "local · .kdbx"}</span
      >
    </div>
  </div>

  <nav class="nav" aria-label="Sections du coffre">
    <div class="nav__group">
      <p class="nav__label">Coffre</p>
      <button
        class="nav-item"
        class:is-active={view === "vault" &&
          filter === "all" &&
          selectedGroup === null}
        type="button"
        title="Toutes les entrées"
        aria-current={view === "vault" &&
        filter === "all" &&
        selectedGroup === null
          ? "page"
          : undefined}
        onclick={() => onfilter("all")}
        ondragover={(event) => ondragover(event, "")}
        ondragleave={() => ondragleave("")}
        ondrop={(event) => ondrop(event, "")}
      >
        <Icon name="grid_view" class="icon--sm" />
        <span class="nav-item__label">Toutes les entrées</span>
        <span class="nav-count">{entriesCount}</span>
      </button>
      <button
        class="nav-item"
        class:is-active={view === "vault" &&
          filter === "favorites" &&
          selectedGroup === null}
        type="button"
        title="Favoris"
        aria-current={view === "vault" &&
        filter === "favorites" &&
        selectedGroup === null
          ? "page"
          : undefined}
        onclick={() => onfilter("favorites")}
      >
        <Icon name="star" class="icon--sm" />
        <span class="nav-item__label">Favoris</span>
        {#if favoritesCount > 0}
          <span class="nav-count">{favoritesCount}</span>
        {/if}
      </button>
      <button
        class="nav-item"
        class:is-active={view === "vault" &&
          filter === "review" &&
          selectedGroup === null}
        type="button"
        title="À vérifier"
        aria-current={view === "vault" &&
        filter === "review" &&
        selectedGroup === null
          ? "page"
          : undefined}
        onclick={() => onfilter("review")}
      >
        <Icon name="shield" class="icon--sm" />
        <span class="nav-item__label">À vérifier</span>
        {#if reviewCount > 0}
          <span class="nav-count nav-count--warn">{reviewCount}</span>
        {/if}
      </button>
      <button
        class="nav-item"
        class:is-active={view === "vault" &&
          filter === "recent" &&
          selectedGroup === null}
        type="button"
        title="Récents"
        aria-current={view === "vault" &&
        filter === "recent" &&
        selectedGroup === null
          ? "page"
          : undefined}
        onclick={() => onfilter("recent")}
      >
        <Icon name="history" class="icon--sm" />
        <span class="nav-item__label">Récents</span>
      </button>
    </div>

    <div class="nav__group">
      <p class="nav__label">Dossiers</p>
      {#each groups as group (group.path)}
        {#if renamingPath === group.path}
          <div class="dir-row is-editing" data-depth={Math.min(group.depth, 6)}>
            <Icon name="folder" class="icon--sm" />
            <!-- svelte-ignore a11y_autofocus -->
            <input
              class="dir-input"
              aria-label="Nouveau nom du dossier"
              bind:value={renamingName}
              autofocus
              onkeydown={(event) => {
                if (event.key === "Enter") oncommitrename();
                if (event.key === "Escape") oncancelrename();
              }}
              onblur={oncommitrename}
            />
          </div>
        {:else}
          <div
            class="dir-row"
            class:is-active={selectedGroup === group.path}
            class:drop-hover={dropTarget === group.path}
            data-depth={Math.min(group.depth, 6)}
            role="group"
            title={group.name}
            ondragover={(event) => ondragover(event, group.path)}
            ondragleave={() => ondragleave(group.path)}
            ondrop={(event) => ondrop(event, group.path)}
          >
            <button
              class="nav-item dir-main"
              type="button"
              onclick={() => onselectgroup(group.path)}
              aria-current={selectedGroup === group.path ? "page" : undefined}
              aria-label={`${group.name}, ${group.total_entries} entrée(s)`}
            >
              <Icon name="folder" class="icon--sm" />
              <span class="nav-item__label">{group.name}</span>
              <span class="nav-count">{group.total_entries}</span>
            </button>
            <span class="dir-actions">
              <button
                class="icon-btn"
                type="button"
                title="Renommer le dossier"
                aria-label={`Renommer ${group.name}`}
                onclick={() => onstartrename(group)}
              >
                <Icon name="edit" class="icon--sm" />
              </button>
              <button
                class="icon-btn danger"
                type="button"
                title="Supprimer le dossier"
                aria-label={`Supprimer ${group.name}`}
                onclick={() => ondeletegroup(group)}
              >
                <Icon name="delete" class="icon--sm" />
              </button>
            </span>
          </div>
        {/if}
      {/each}

      {#if creatingGroup}
        <div class="dir-row is-editing" data-depth={Math.min(creatingDepth, 6)}>
          <Icon name="folder" class="icon--sm" />
          <!-- svelte-ignore a11y_autofocus -->
          <input
            class="dir-input"
            placeholder="Nom du dossier"
            aria-label="Nom du nouveau dossier"
            bind:value={newGroupName}
            autofocus
            onkeydown={(event) => {
              if (event.key === "Enter") oncommitcreate();
              if (event.key === "Escape") oncancelcreate();
            }}
            onblur={oncommitcreate}
          />
        </div>
      {:else}
        <button class="nav-item new-dir" type="button" onclick={onstartcreate}>
          <Icon name="add" class="icon--sm" />
          <span class="nav-item__label">Nouveau dossier</span>
        </button>
      {/if}
    </div>

    <div class="nav__group">
      <p class="nav__label">Outils</p>
      <button
        class="nav-item"
        class:is-active={view === "generator"}
        type="button"
        title="Générateur de mots de passe"
        aria-current={view === "generator" ? "page" : undefined}
        onclick={() => onview("generator")}
      >
        <Icon name="key" class="icon--sm" />
        <span class="nav-item__label">Générateur</span>
      </button>
      <button
        class="nav-item"
        class:is-active={view === "settings"}
        type="button"
        title="Réglages"
        aria-current={view === "settings" ? "page" : undefined}
        onclick={() => onview("settings")}
      >
        <Icon name="settings" class="icon--sm" />
        <span class="nav-item__label">Réglages</span>
      </button>
    </div>
  </nav>

  <div class="sidebar__footer">
    <div class="local-note">
      <Icon name="verified_user" class="icon--sm" />
      <div>
        <strong>Chiffré localement</strong>
        <span>Aucune donnée ne quitte cet appareil.</span>
      </div>
    </div>
    <div class="sidebar__actions">
      <button
        class="btn btn--ghost btn--sm"
        type="button"
        aria-label="Verrouiller le coffre"
        title="Verrouiller le coffre"
        onclick={onlock}
      >
        <Icon name="lock" class="icon--sm" /><span>Verrouiller</span>
      </button>
      <ThemeToggle />
    </div>
  </div>
</aside>

<style>
  .dir-row {
    position: relative;
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
    border-radius: var(--radius-md);
    color: var(--on-surface-variant);
  }

  .dir-row[data-depth="1"] { padding-left: 10px; }
  .dir-row[data-depth="2"] { padding-left: 20px; }
  .dir-row[data-depth="3"] { padding-left: 30px; }
  .dir-row[data-depth="4"] { padding-left: 40px; }
  .dir-row[data-depth="5"] { padding-left: 50px; }
  .dir-row[data-depth="6"] { padding-left: 60px; }

  .dir-row:hover {
    background: var(--app-hover);
    color: var(--on-surface);
  }

  .dir-row.is-active {
    background: var(--md-sys-color-primary-container);
    color: var(--on-primary-container);
  }

  .dir-row.drop-hover {
    box-shadow: inset 0 0 0 1px var(--md-sys-color-primary);
  }

  .dir-main {
    flex: 1;
    min-width: 0;
    min-height: 38px;
    padding: 0 8px;
    font-size: 13px;
  }

  .dir-actions {
    display: none;
    align-items: center;
    padding-right: 2px;
  }

  .dir-row:hover .dir-actions,
  .dir-row:focus-within .dir-actions,
  .dir-row.is-active .dir-actions {
    display: flex;
  }

  .dir-actions .icon-btn {
    width: 28px;
    height: 28px;
    border-radius: 8px;
  }

  .dir-row.is-editing {
    gap: 6px;
    padding: 4px 6px;
  }

  .dir-row.is-editing > :global(.icon) {
    margin-left: 6px;
  }

  .dir-input {
    flex: 1;
    min-width: 0;
    min-height: 32px;
    padding: 0 8px;
    border: 1px solid var(--app-control-border);
    border-radius: var(--radius-sm);
    background: var(--app-field);
    color: var(--on-surface);
    font-size: 12.5px;
  }

  .dir-input:focus-visible {
    outline: 0;
    border-color: var(--md-sys-color-primary);
    box-shadow: 0 0 0 3px var(--app-ring);
  }

  .new-dir {
    color: var(--on-surface-variant);
    font-size: 13px;
  }
</style>
