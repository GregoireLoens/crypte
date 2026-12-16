<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "$lib/api";
  import type {
    EntryDetails,
    EntryDraft,
    EntryInfo,
    GroupInfo,
    VaultStatus,
  } from "$lib/types";
  import Icon from "$lib/components/Icon.svelte";
  import LockScreen from "$lib/components/LockScreen.svelte";
  import SchemeSelect from "$lib/components/SchemeSelect.svelte";
  import EntryList from "$lib/components/EntryList.svelte";
  import EntryDetail from "$lib/components/EntryDetail.svelte";
  import EntryEditor from "$lib/components/EntryEditor.svelte";

  let unlocked = $state(false);
  let status = $state<VaultStatus | null>(null);
  let entries = $state<EntryInfo[]>([]);
  let groups = $state<GroupInfo[]>([]);
  let selectedGroup = $state<string | null>(null);
  let query = $state("");
  let selected = $state<string | null>(null);
  let details = $state<EntryDetails | null>(null);
  let error = $state("");

  // Création / renommage inline d'un dossier dans le rail.
  let creatingGroup = $state(false);
  let creatingDepth = $state(0);
  let newGroupName = $state("");
  let renamingPath = $state<string | null>(null);
  let renamingName = $state("");

  // Cible de glisser-déposer d'entrée (chemin de groupe, "" = racine).
  let dropTarget = $state<string | null>(null);

  // Vue mono-panneau sous 760 px : liste OU détail, piloté par la sélection.
  let narrow = $state(false);

  // Éditeur
  let editor = $state<
    | null
    | { mode: "new"; group: string }
    | { mode: "edit"; uuid: string; initial: EntryDraft; group: string }
  >(null);

  const vaultName = $derived(
    status ? (status.path.split(/[\\/]/).pop() ?? status.path) : "",
  );

  const filteredEntries = $derived(
    selectedGroup === null
      ? entries
      : entries.filter(
          (e) => e.group === selectedGroup || e.group.startsWith(selectedGroup + "/"),
        ),
  );

  const listTitle = $derived(
    selectedGroup === null
      ? "Coffre"
      : (selectedGroup.split("/").pop() ?? selectedGroup),
  );

  const selectedGroupInfo = $derived(
    groups.find((g) => g.path === selectedGroup) ?? null,
  );

  let searchTimer: ReturnType<typeof setTimeout> | null = null;

  onMount(async () => {
    const s = await api.vaultStatus();
    if (s) {
      status = s;
      unlocked = true;
      await refresh();
    }
  });

  onMount(() => {
    const mq = window.matchMedia("(max-width: 760px)");
    const update = () => (narrow = mq.matches);
    update();
    mq.addEventListener("change", update);
    return () => mq.removeEventListener("change", update);
  });

  async function refresh() {
    try {
      entries = query ? await api.entriesSearch(query) : await api.entriesList();
      groups = await api.groupsList();
      status = await api.vaultStatus();
      if (selected && !entries.some((e) => e.uuid === selected)) {
        selected = null;
        details = null;
      }
    } catch (e) {
      setError(e);
    }
  }

  function onSearchInput() {
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(refresh, 200);
  }

  async function selectEntry(uuid: string) {
    error = "";
    try {
      details = await api.entryGet(uuid);
      selected = uuid;
    } catch (e) {
      setError(e);
    }
  }

  /** Vue mono-panneau (étroite) : revient à la liste. */
  function backToList() {
    selected = null;
    details = null;
  }

  /** Filtre la liste sur un dossier (`null` = toutes les entrées). */
  function selectGroup(path: string | null) {
    selectedGroup = path;
    if (details && path !== null) {
      const g = details.info.group;
      if (g !== path && !g.startsWith(path + "/")) {
        selected = null;
        details = null;
      }
    }
  }

  function startCreateGroup() {
    creatingDepth =
      selectedGroup === null
        ? 0
        : (groups.find((g) => g.path === selectedGroup)?.depth ?? 0) + 1;
    newGroupName = "";
    creatingGroup = true;
  }

  async function commitCreateGroup() {
    if (!creatingGroup) return;
    creatingGroup = false;
    const name = newGroupName.trim();
    if (!name) return;
    const path = selectedGroup ? `${selectedGroup}/${name}` : name;
    try {
      await api.groupCreate(path);
      await refresh();
      selectGroup(path);
    } catch (e) {
      setError(e);
    }
  }

  function startRenameGroup(group: GroupInfo) {
    renamingPath = group.path;
    renamingName = group.name;
  }

  async function commitRenameGroup() {
    if (renamingPath === null) return;
    const path = renamingPath;
    const name = renamingName.trim();
    renamingPath = null;
    if (!name || name === path.split("/").pop()) return;
    try {
      await api.groupRename(path, name);
      const parent = path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "";
      const newPath = parent ? `${parent}/${name}` : name;
      if (selectedGroup === path || selectedGroup?.startsWith(path + "/")) {
        selectedGroup = newPath + (selectedGroup.slice(path.length) || "");
      }
      await refresh();
    } catch (e) {
      setError(e);
    }
  }

  async function deleteGroup(group: GroupInfo) {
    const count = group.total_entries;
    if (
      !confirm(
        `Supprimer le dossier « ${group.name} » ?\n` +
          (count > 0
            ? `Ses ${count} entrée(s) et sous-dossiers seront aussi supprimés.\n`
            : "") +
          "Enregistrez pour appliquer définitivement.",
      )
    ) {
      return;
    }
    try {
      await api.groupDelete(group.path);
      if (
        selectedGroup === group.path ||
        selectedGroup?.startsWith(group.path + "/")
      ) {
        selectGroup(null);
        selected = null;
        details = null;
      }
      await refresh();
    } catch (e) {
      setError(e);
    }
  }

  function onGroupDragOver(event: DragEvent, path: string) {
    event.preventDefault();
    dropTarget = path;
  }

  function onGroupDragLeave(path: string) {
    if (dropTarget === path) dropTarget = null;
  }

  async function onGroupDrop(event: DragEvent, path: string) {
    event.preventDefault();
    const uuid = event.dataTransfer?.getData("text/plain");
    dropTarget = null;
    if (!uuid) return;
    try {
      await api.entryMove(uuid, path);
      await refresh();
      if (uuid === selected) {
        details = await api.entryGet(uuid);
      }
    } catch (e) {
      setError(e);
    }
  }

  function setError(e: unknown) {
    error = String(e);
  }

  async function saveVault() {
    try {
      status = await api.vaultSave();
    } catch (e) {
      setError(e);
    }
  }

  async function lock() {
    await api.vaultLock();
    unlocked = false;
    entries = [];
    groups = [];
    selectedGroup = null;
    selected = null;
    details = null;
    status = null;
    query = "";
  }

  function openNew() {
    editor = { mode: "new", group: selectedGroup ?? "" };
  }

  function openEdit() {
    if (!details) return;
    editor = {
      mode: "edit",
      uuid: details.info.uuid,
      group: details.info.group,
      initial: {
        title: details.info.title,
        username: details.info.username,
        password: details.password,
        url: details.info.url,
        notes: details.notes,
      },
    };
  }

  async function onEditorSave(group: string, draft: EntryDraft) {
    if (editor?.mode === "new") {
      const uuid = await api.entryAdd(group, draft);
      editor = null;
      await refresh();
      await selectEntry(uuid);
    } else if (editor?.mode === "edit") {
      const uuid = editor.uuid;
      const previousGroup = editor.group;
      // En édition, les champs vides deviennent des chaînes vides
      // (le `None` signifierait « conserver la valeur existante »).
      await api.entryUpdate(uuid, {
        title: draft.title,
        username: draft.username ?? "",
        password: draft.password ?? "",
        url: draft.url ?? "",
        notes: draft.notes ?? "",
      });
      // Le champ Groupe déplace réellement l'entrée (historique conservé).
      if (group !== previousGroup) {
        await api.entryMove(uuid, group);
      }
      editor = null;
      await refresh();
      await selectEntry(uuid);
    }
  }

  async function onDelete() {
    if (!details) return;
    if (!confirm(`Supprimer « ${details.info.title} » ?`)) return;
    try {
      await api.entryDelete(details.info.uuid);
      selected = null;
      details = null;
      await refresh();
    } catch (e) {
      setError(e);
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && event.key === "s") {
      event.preventDefault();
      saveVault();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if !unlocked}
  <LockScreen
    onUnlocked={async () => {
      unlocked = true;
      error = "";
      await refresh();
    }}
  />
{:else}
  <div class="app" class:show-detail={narrow && details !== null}>
    <header class="topbar">
      <div class="brand">
        <svg class="brand-door" viewBox="0 0 64 64" width="24" height="24" aria-hidden="true">
          <defs>
            <mask id="topbar-keyhole" maskUnits="userSpaceOnUse" x="0" y="0" width="64" height="64">
              <rect width="64" height="64" fill="#fff" />
              <circle cx="32" cy="32" r="3.5" fill="#000" />
              <path d="M30.2 34h3.6l1 7.1a1.3 1.3 0 0 1-1.3 1.5h-2a1.3 1.3 0 0 1-1.3-1.5Z" fill="#000" />
            </mask>
          </defs>
          <path d="M18 50V30a14 14 0 0 1 28 0v20Z" mask="url(#topbar-keyhole)" />
        </svg>
        <span class="brand-name">Crypte</span>
      </div>
      <span class="sep" aria-hidden="true"></span>
      <span class="window-title" title={status?.path}>
        {vaultName} — {entries.length} entrée{entries.length > 1 ? "s" : ""}
      </span>
      <div class="spacer"></div>
      <SchemeSelect />
      <button class="btn filled compact" onclick={saveVault} disabled={!status?.dirty}>
        <Icon name="check" /><span class="save-label">Enregistrer</span>
      </button>
    </header>

    {#if error}
      <div class="error-banner top-error" role="alert">
        <Icon name="alert" />
        <span class="top-error-text">{error}</span>
        <button
          class="icon-btn small top-error-close"
          aria-label="Fermer le message"
          onclick={() => (error = "")}
        >
          <Icon name="x" />
        </button>
      </div>
    {/if}

    <div class="content">
      <aside class="rail">
        <p class="rail-label">Coffre</p>
        <button
          class="rail-item"
          class:active={selectedGroup === null}
          class:drop-hover={dropTarget === ""}
          onclick={() => selectGroup(null)}
          ondragover={(e) => onGroupDragOver(e, "")}
          ondragleave={() => onGroupDragLeave("")}
          ondrop={(e) => onGroupDrop(e, "")}
        >
          <Icon name="grid" fill={selectedGroup === null} /><span>Toutes les entrées</span>
        </button>
        <button class="rail-item" onclick={openNew}>
          <Icon name="plus" /><span>Nouvelle entrée</span>
        </button>

        <div class="group-tree" aria-label="Dossiers du coffre">
          {#each groups as group (group.path)}
            {#if renamingPath === group.path}
              <div class="group-row editing" data-depth={Math.min(group.depth, 8)}>
                <Icon name="folder" />
                <!-- svelte-ignore a11y_autofocus -->
                <input
                  class="group-edit-input"
                  aria-label="Nouveau nom du dossier"
                  bind:value={renamingName}
                  autofocus
                  onkeydown={(e) => {
                    if (e.key === "Enter") commitRenameGroup();
                    if (e.key === "Escape") renamingPath = null;
                  }}
                  onblur={commitRenameGroup}
                />
              </div>
            {:else}
              <div
                class="group-row"
                role="group"
                class:active={selectedGroup === group.path}
                class:drop-hover={dropTarget === group.path}
                data-depth={Math.min(group.depth, 8)}
                ondragover={(e) => onGroupDragOver(e, group.path)}
                ondragleave={() => onGroupDragLeave(group.path)}
                ondrop={(e) => onGroupDrop(e, group.path)}
              >
                <button
                  class="group-main"
                  onclick={() => selectGroup(group.path)}
                  aria-current={selectedGroup === group.path || undefined}
                >
                  <Icon name="folder" fill={selectedGroup === group.path} />
                  <span class="group-name">{group.name}</span>
                  <span class="group-count">{group.total_entries}</span>
                </button>
                <span class="group-actions">
                  <button
                    class="icon-btn mini"
                    title="Renommer le dossier"
                    aria-label={`Renommer ${group.name}`}
                    onclick={() => startRenameGroup(group)}
                  >
                    <Icon name="edit" />
                  </button>
                  <button
                    class="icon-btn mini danger"
                    title="Supprimer le dossier"
                    aria-label={`Supprimer ${group.name}`}
                    onclick={() => deleteGroup(group)}
                  >
                    <Icon name="trash" />
                  </button>
                </span>
              </div>
            {/if}
          {/each}

          {#if creatingGroup}
            <div class="group-row editing" data-depth={Math.min(creatingDepth, 8)}>
              <Icon name="folder" />
              <!-- svelte-ignore a11y_autofocus -->
              <input
                class="group-edit-input"
                placeholder="Nom du dossier"
                aria-label="Nom du nouveau dossier"
                bind:value={newGroupName}
                autofocus
                onkeydown={(e) => {
                  if (e.key === "Enter") commitCreateGroup();
                  if (e.key === "Escape") creatingGroup = false;
                }}
                onblur={commitCreateGroup}
              />
            </div>
          {:else}
            <button class="rail-item new-group" onclick={startCreateGroup}>
              <Icon name="plus" /><span>Nouveau dossier</span>
            </button>
          {/if}
        </div>

        <span class="rail-spacer"></span>
        <div class="rail-note">
          <span class="rail-note-label">Base locale</span>
          <span class="rail-note-value" title={status?.path}>
            {vaultName}{status?.dirty ? " · modifié" : ""}
          </span>
        </div>
        <button class="rail-lock" onclick={lock}>
          <Icon name="lock" /><span>Verrouiller</span>
        </button>
      </aside>

      <section class="list-col" aria-label="Liste des entrées">
        <div class="list-head">
          <div>
            <h2 class="list-title">{listTitle}</h2>
            <p class="list-count">
              {filteredEntries.length} entrée{filteredEntries.length > 1 ? "s" : ""} · chiffré
            </p>
          </div>
        </div>
        <div class="md-field md-field--outlined search-field">
          <input
            id="vault-search"
            type="search"
            placeholder=" "
            aria-label="Rechercher dans le coffre"
            bind:value={query}
            oninput={onSearchInput}
          />
          <label for="vault-search">Rechercher…</label>
          <span class="trailing">
            <Icon name="search" />
          </span>
        </div>

        <!-- Contrôles de dossiers en vue étroite (le rail est masqué sous 760 px) -->
        <div class="narrow-group-controls">
          <select
            class="narrow-group-select"
            aria-label="Dossier"
            value={selectedGroup ?? ""}
            onchange={(e) =>
              selectGroup((e.target as HTMLSelectElement).value || null)}
          >
            <option value="">Toutes les entrées</option>
            {#each groups as g (g.path)}
              <option value={g.path}>
                {"— ".repeat(g.depth)}{g.name} ({g.total_entries})
              </option>
            {/each}
          </select>
          <button
            class="icon-btn tonal-icon"
            title="Nouveau dossier"
            aria-label="Nouveau dossier"
            onclick={startCreateGroup}
          >
            <Icon name="plus" />
          </button>
          {#if selectedGroupInfo}
            <button
              class="icon-btn"
              title="Renommer le dossier"
              aria-label={`Renommer ${selectedGroupInfo.name}`}
              onclick={() => startRenameGroup(selectedGroupInfo)}
            >
              <Icon name="edit" />
            </button>
            <button
              class="icon-btn danger"
              title="Supprimer le dossier"
              aria-label={`Supprimer ${selectedGroupInfo.name}`}
              onclick={() => selectedGroupInfo && deleteGroup(selectedGroupInfo)}
            >
              <Icon name="trash" />
            </button>
          {/if}
        </div>

        {#if creatingGroup}
          <div class="narrow-group-form">
            <!-- svelte-ignore a11y_autofocus -->
            <input
              class="group-edit-input"
              placeholder="Nom du dossier"
              aria-label="Nom du nouveau dossier"
              bind:value={newGroupName}
              autofocus
              onkeydown={(e) => {
                if (e.key === "Enter") commitCreateGroup();
                if (e.key === "Escape") creatingGroup = false;
              }}
            />
            <button
              class="icon-btn tonal-icon"
              title="Créer"
              aria-label="Créer le dossier"
              onclick={commitCreateGroup}
            >
              <Icon name="check" />
            </button>
            <button
              class="icon-btn"
              title="Annuler"
              aria-label="Annuler"
              onclick={() => (creatingGroup = false)}
            >
              <Icon name="x" />
            </button>
          </div>
        {/if}

        {#if renamingPath}
          <div class="narrow-group-form">
            <!-- svelte-ignore a11y_autofocus -->
            <input
              class="group-edit-input"
              aria-label="Nouveau nom du dossier"
              bind:value={renamingName}
              autofocus
              onkeydown={(e) => {
                if (e.key === "Enter") commitRenameGroup();
                if (e.key === "Escape") renamingPath = null;
              }}
            />
            <button
              class="icon-btn tonal-icon"
              title="Renommer"
              aria-label="Confirmer le renommage"
              onclick={commitRenameGroup}
            >
              <Icon name="check" />
            </button>
            <button
              class="icon-btn"
              title="Annuler"
              aria-label="Annuler"
              onclick={() => (renamingPath = null)}
            >
              <Icon name="x" />
            </button>
          </div>
        {/if}

        <EntryList entries={filteredEntries} {selected} onselect={selectEntry} />
        <button
          class="md-fab md-fab--small app-fab"
          title="Nouvelle entrée"
          aria-label="Nouvelle entrée"
          onclick={openNew}
        >
          <Icon name="plus" />
        </button>
      </section>

      <main class="detail-col">
        {#if details}
          <EntryDetail {details} onedit={openEdit} ondelete={onDelete} onback={backToList} />
        {:else}
          <div class="placeholder">
            <svg class="brand-door" viewBox="0 0 64 64" width="48" height="48" aria-hidden="true">
              <defs>
                <mask id="placeholder-keyhole" maskUnits="userSpaceOnUse" x="0" y="0" width="64" height="64">
                  <rect width="64" height="64" fill="#fff" />
                  <circle cx="32" cy="32" r="3.5" fill="#000" />
                  <path d="M30.2 34h3.6l1 7.1a1.3 1.3 0 0 1-1.3 1.5h-2a1.3 1.3 0 0 1-1.3-1.5Z" fill="#000" />
                </mask>
              </defs>
              <path d="M18 50V30a14 14 0 0 1 28 0v20Z" mask="url(#placeholder-keyhole)" />
            </svg>
            <p class="muted">Sélectionnez une entrée, ou créez-en une nouvelle.</p>
            <button class="btn tonal compact" onclick={openNew}>
              <Icon name="plus" />Nouvelle entrée
            </button>
          </div>
        {/if}
      </main>
    </div>

    <footer class="statusbar">
      <span><span class="status-dot" aria-hidden="true"></span>Coffre déverrouillé</span>
      <span class="hide-narrow"><Icon name="shield" class="icon-sm" />Zero-knowledge · KDBX local</span>
      <span class="status-right">
        <Icon name="clock" class="icon-sm" />{status?.dirty
          ? "Modifications non enregistrées"
          : "Sauvegarde à jour"}
      </span>
    </footer>
  </div>

  {#if editor}
    <EntryEditor
      title={editor.mode === "new" ? "Nouvelle entrée" : "Modifier l’entrée"}
      initialGroup={editor.mode === "new" ? "" : editor.group}
      initial={editor.mode === "new" ? { title: "" } : editor.initial}
      onSave={onEditorSave}
      onClose={() => (editor = null)}
    />
  {/if}
{/if}

<style>
  .app {
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--md-sys-color-surface-container-low);
    color: var(--md-sys-color-on-surface);
  }

  /* Barre de titre (mock .app-topbar) */
  .topbar {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 60px;
    padding: 0 16px;
    border-bottom: 1px solid var(--md-sys-color-outline-variant);
    background: var(--md-sys-color-surface-container);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    font-size: 15px;
    font-weight: 600;
    color: var(--md-sys-color-on-surface);
  }

  .brand-door {
    fill: var(--md-sys-color-primary);
    flex: 0 0 auto;
  }

  .sep {
    width: 1px;
    height: 14px;
    background: var(--md-sys-color-outline-variant);
  }

  .window-title {
    overflow: hidden;
    color: var(--md-sys-color-on-surface-variant);
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .spacer {
    flex: 1;
  }

  .top-error {
    margin: 10px 16px 0;
  }

  .top-error-text {
    flex: 1;
    min-width: 0;
  }

  .top-error-close {
    margin: -4px -6px -4px 0;
  }

  /* Trois colonnes (mock .window-body) */
  .content {
    flex: 1;
    display: grid;
    grid-template-columns: 216px minmax(280px, 360px) minmax(0, 1fr);
    min-height: 0;
  }

  .rail {
    display: flex;
    flex-direction: column;
    gap: 5px;
    min-width: 0;
    padding: 16px 12px;
    border-right: 1px solid var(--outline-variant);
    background: var(--surface-container-low);
  }

  .rail-label {
    margin: 4px 8px 6px;
    color: var(--md-sys-color-on-surface-variant);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }

  .rail-item {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    min-height: 40px;
    padding: 0 12px 0 4px;
    border: 0;
    border-radius: 16px;
    background: transparent;
    color: var(--md-sys-color-on-surface-variant);
    font-size: 13px;
    font-weight: 500;
    text-align: left;
    transition:
      background var(--duration) var(--ease),
      color var(--duration) var(--ease);
  }

  /* Indicateur pilule M3 derrière l'icône de l'item actif (rail de navigation). */
  .rail-item :global(.icon) {
    font-size: 22px;
    padding: 4px 16px;
    border-radius: 999px;
  }

  .rail-item:hover {
    background: color-mix(in srgb, var(--md-sys-color-on-surface) 8%, transparent);
    color: var(--md-sys-color-on-surface);
  }

  .rail-item.active {
    color: var(--md-sys-color-on-secondary-container);
  }

  .rail-item.active :global(.icon) {
    background: var(--md-sys-color-secondary-container);
  }

  .rail-item.drop-hover {
    background: var(--md-sys-color-primary-container);
    color: var(--md-sys-color-on-primary-container);
    box-shadow: inset 0 0 0 1px var(--md-sys-color-primary);
  }

  /* Arborescence des dossiers (groupes KDBX) */
  .group-tree {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-height: 0;
    overflow-y: auto;
  }

  .group-row {
    display: flex;
    align-items: center;
    gap: 2px;
    padding-left: calc(8px + var(--depth, 0) * 16px);
    border-radius: var(--radius-sm);
    color: var(--on-surface-variant);
    transition: background var(--duration) var(--ease), color var(--duration) var(--ease);
  }

  /* Profondeur d'imbrication via attribut (pas de style= inline, CSP stricte).
     Au-delà de 8 niveaux l'indentation est plafonnée. */
  .group-row[data-depth="0"] { --depth: 0; }
  .group-row[data-depth="1"] { --depth: 1; }
  .group-row[data-depth="2"] { --depth: 2; }
  .group-row[data-depth="3"] { --depth: 3; }
  .group-row[data-depth="4"] { --depth: 4; }
  .group-row[data-depth="5"] { --depth: 5; }
  .group-row[data-depth="6"] { --depth: 6; }
  .group-row[data-depth="7"] { --depth: 7; }
  .group-row[data-depth="8"] { --depth: 8; }

  .group-row:hover {
    background: color-mix(in srgb, var(--on-surface) 6%, transparent);
    color: var(--on-surface);
  }

  .group-row.active {
    color: var(--md-sys-color-on-secondary-container);
  }

  .group-row.active .group-main :global(.icon) {
    background: var(--md-sys-color-secondary-container);
  }

  .group-row.drop-hover {
    background: var(--md-sys-color-primary-container);
    color: var(--md-sys-color-on-primary-container);
    box-shadow: inset 0 0 0 1px var(--md-sys-color-primary);
  }

  .group-main {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: 1;
    min-width: 0;
    min-height: 36px;
    padding: 0 6px;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 0.85rem;
    text-align: left;
  }

  .group-main :global(.icon) {
    font-size: 20px;
    padding: 3px 12px;
    border-radius: 999px;
  }

  .group-row.active .group-main {
    font-weight: 500;
  }

  .group-name {
    flex: 1;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .group-count {
    font-size: 11px;
    font-weight: 500;
    color: var(--md-sys-color-on-surface-variant);
  }

  .group-row.active .group-count {
    color: inherit;
    opacity: 0.75;
  }

  .group-actions {
    display: none;
    align-items: center;
    gap: 2px;
    padding-right: 4px;
  }

  .group-row.active .group-actions {
    display: flex;
  }

  .group-actions .icon-btn {
    width: 24px;
    height: 24px;
  }

  .group-actions :global(.icon) {
    font-size: 16px;
  }

  .group-row.editing {
    gap: 8px;
    min-height: 38px;
    padding-top: 2px;
    padding-bottom: 2px;
    padding-right: 8px;
  }

  .group-row.editing :global(.icon) {
    font-size: 20px;
    margin-left: 6px;
  }

  .group-edit-input {
    flex: 1;
    min-width: 0;
    min-height: 32px;
    padding: 4px 10px;
    border: 1px solid var(--md-sys-color-outline);
    border-radius: var(--md-sys-shape-corner-extra-small);
    background: var(--md-sys-color-surface-container-lowest);
    color: var(--md-sys-color-on-surface);
    font-size: 13px;
  }

  .group-edit-input:focus {
    border: 2px solid var(--md-sys-color-primary);
    outline: none;
  }

  .new-group {
    margin-top: 4px;
    border: 1px dashed var(--md-sys-color-outline-variant);
    border-radius: 16px;
  }

  .rail-spacer {
    flex: 1;
  }

  .rail-note {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-bottom: 8px;
    padding: 10px;
    border: 1px dashed var(--outline-variant);
    border-radius: var(--radius-sm);
  }

  .rail-note-label {
    color: var(--md-sys-color-on-surface-variant);
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .rail-note-value {
    overflow: hidden;
    font-size: 0.75rem;
    font-weight: 600;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .rail-lock {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: 40px;
    margin-bottom: 4px;
    border: 1px solid var(--md-sys-color-outline);
    border-radius: 999px;
    background: transparent;
    color: var(--md-sys-color-primary);
    font-size: 13px;
    font-weight: 500;
    transition: background var(--duration) var(--ease);
  }

  .rail-lock:hover {
    background: color-mix(in srgb, var(--md-sys-color-primary) 8%, transparent);
  }

  .rail-lock :global(.icon) {
    font-size: 18px;
  }

  .list-col {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: 16px;
    border-right: 1px solid var(--md-sys-color-outline-variant);
    background: var(--md-sys-color-surface-container-lowest);
    --field-label-bg: var(--md-sys-color-surface-container-lowest);
  }

  .list-head {
    margin-bottom: 12px;
  }

  .list-title {
    margin: 0;
    font-size: 18px;
    font-weight: 500;
    line-height: 1.2;
  }

  .list-count {
    margin: 2px 0 0;
    color: var(--md-sys-color-on-surface-variant);
    font-size: 11px;
  }

  .search-field {
    margin-bottom: 12px;
  }

  .search-field input {
    padding-right: 48px;
  }

  .app-fab {
    align-self: flex-end;
    flex: 0 0 auto;
    margin-top: 12px;
  }

  /* Contrôles de dossiers en vue étroite (rail masqué) */
  .narrow-group-controls {
    display: none;
    align-items: center;
    gap: 6px;
    margin-bottom: 10px;
  }

  .narrow-group-select {
    flex: 1;
    min-width: 0;
    min-height: 40px;
    padding: 0 12px;
    border: 1px solid var(--md-sys-color-outline);
    border-radius: 999px;
    background: var(--md-sys-color-surface-container-lowest);
    color: var(--md-sys-color-on-surface);
    font: inherit;
    font-size: 13px;
    font-weight: 500;
  }

  .narrow-group-form {
    display: none;
    align-items: center;
    gap: 6px;
    margin-bottom: 10px;
  }

  .list-col :global(nav) {
    flex: 1;
    min-height: 0;
  }

  .detail-col {
    display: flex;
    min-width: 0;
    min-height: 0;
  }

  .placeholder {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    margin: auto;
    padding: 24px;
    text-align: center;
  }

  .placeholder p {
    margin: 0;
  }

  /* Barre de statut */
  .statusbar {
    display: flex;
    align-items: center;
    gap: 18px;
    min-height: 34px;
    padding: 0 16px;
    border-top: 1px solid var(--md-sys-color-outline-variant);
    background: var(--md-sys-color-surface-container);
    color: var(--md-sys-color-on-surface-variant);
    font-size: 11px;
    font-weight: 500;
  }

  .statusbar span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .statusbar :global(.icon) {
    font-size: 16px;
  }

  .status-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--success);
  }

  .status-right {
    margin-left: auto;
  }

  /* Responsive : colonnes qui se resserrent, puis rail en icônes seules,
     puis vue mono-panneau (liste OU détail) sous 760 px. */
  @media (max-width: 1100px) {
    .content {
      grid-template-columns: 200px minmax(260px, 330px) minmax(0, 1fr);
    }
  }

  @media (max-width: 980px) {
    .content {
      grid-template-columns: 176px minmax(250px, 320px) minmax(0, 1fr);
    }
  }

  @media (max-width: 860px) {
    .content {
      grid-template-columns: 68px minmax(240px, 300px) minmax(0, 1fr);
    }

    .rail {
      padding: 16px 8px;
    }

    .rail-label,
    .rail-note,
    .rail-item span,
    .rail-lock span,
    .group-name,
    .group-count,
    .group-actions {
      display: none;
    }

    .rail-item,
    .rail-lock {
      justify-content: center;
      padding: 0;
    }

    .rail-item :global(.icon),
    .group-main :global(.icon) {
      padding: 4px 12px;
    }

    .group-row {
      padding-left: 4px;
    }

    .group-main {
      justify-content: center;
      padding: 0;
    }
  }

  @media (max-width: 760px) {
    .content {
      grid-template-columns: minmax(0, 1fr);
    }

    .rail {
      display: none;
    }

    .list-col {
      border-right: 0;
    }

    .detail-col {
      display: none;
    }

    .app.show-detail .detail-col {
      display: flex;
    }

    .app.show-detail .list-col {
      display: none;
    }

    .narrow-group-controls,
    .narrow-group-form {
      display: flex;
    }
  }

  @media (max-width: 640px) {
    .topbar {
      gap: 8px;
      padding: 0 10px;
    }

    .sep,
    .window-title {
      display: none;
    }

    :global(.scheme-control select) {
      max-width: 118px;
    }

    .statusbar .hide-narrow {
      display: none;
    }

    .statusbar span {
      min-width: 0;
      overflow: hidden;
      white-space: nowrap;
      text-overflow: ellipsis;
    }
  }

  @media (max-width: 460px) {
    .brand-name,
    .save-label {
      display: none;
    }

    .topbar .btn.compact {
      padding: 0 10px;
    }
  }
</style>
