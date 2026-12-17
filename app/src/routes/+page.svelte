<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
  import * as api from "$lib/api";
  import type {
    EntryDetails,
    EntryDraft,
    EntryInfo,
    GroupInfo,
    Settings,
    VaultStatus,
  } from "$lib/types";
  import { clearClipboardNow, setClipboardClearSeconds } from "$lib/clipboard";
  import Icon from "$lib/components/Icon.svelte";
  import LockScreen from "$lib/components/LockScreen.svelte";
  import SchemeSelect from "$lib/components/SchemeSelect.svelte";
  import EntryList from "$lib/components/EntryList.svelte";
  import EntryDetail from "$lib/components/EntryDetail.svelte";
  import EntryEditor from "$lib/components/EntryEditor.svelte";
  import SettingsDialog from "$lib/components/SettingsDialog.svelte";

  let unlocked = $state(false);
  let status = $state<VaultStatus | null>(null);
  let entries = $state<EntryInfo[]>([]);
  let groups = $state<GroupInfo[]>([]);
  let selectedGroup = $state<string | null>(null);
  let query = $state("");
  let selected = $state<string | null>(null);
  let details = $state<EntryDetails | null>(null);
  let error = $state("");
  let settings = $state<Settings>({
    clipboard_clear_seconds: 20,
    auto_lock_minutes: 5,
    clear_clipboard_on_lock: true,
  });
  let showSettings = $state(false);
  let lastActivity = Date.now();
  let unlistenClose: (() => void) | null = null;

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
      ? "Toutes les entrées"
      : (selectedGroup.split("/").pop() ?? selectedGroup),
  );

  const selectedGroupInfo = $derived(
    groups.find((g) => g.path === selectedGroup) ?? null,
  );

  let searchTimer: ReturnType<typeof setTimeout> | null = null;

  onMount(async () => {
    try {
      settings = await api.settingsGet();
      setClipboardClearSeconds(settings.clipboard_clear_seconds);
    } catch (e) {
      setError(e);
    }
    const s = await api.vaultStatus();
    if (s) {
      status = s;
      unlocked = true;
      lastActivity = Date.now();
      await refresh();
    }
  });

  function markActivity() {
    lastActivity = Date.now();
  }

  // Verrouillage automatique sur inactivité + garde de fermeture de fenêtre.
  onMount(() => {
    const events: (keyof WindowEventMap)[] = [
      "pointerdown",
      "keydown",
      "mousemove",
      "wheel",
      "touchstart",
    ];
    for (const name of events) {
      window.addEventListener(name, markActivity, { passive: true });
    }
    const idleTimer = setInterval(async () => {
      if (!unlocked || settings.auto_lock_minutes <= 0) return;
      if (Date.now() - lastActivity >= settings.auto_lock_minutes * 60_000) {
        lastActivity = Date.now();
        await autoLock();
      }
    }, 5000);

    (async () => {
      try {
        const appWindow = getCurrentWindow();
        unlistenClose = await appWindow.onCloseRequested(async (event) => {
          if (!unlocked || !status?.dirty) return;
          if (
            confirm(
              "Le coffre contient des modifications non enregistrées.\nLes enregistrer avant de fermer ?",
            )
          ) {
            const saved = await saveVault();
            if (!saved) {
              event.preventDefault();
            }
          } else if (
            !confirm(
              "Fermer sans enregistrer ? Les modifications seront perdues.",
            )
          ) {
            event.preventDefault();
          }
        });
      } catch {
        // API fenêtre indisponible (tests navigateur) : rien à nettoyer.
      }
    })();

    return () => {
      for (const name of events) {
        window.removeEventListener(name, markActivity);
      }
      clearInterval(idleTimer);
      unlistenClose?.();
      unlistenClose = null;
    };
  });
  onDestroy(() => unlistenClose?.());

  onMount(() => {
    const mq = window.matchMedia("(max-width: 1080px)");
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

  function clearSearch() {
    query = "";
    if (searchTimer) clearTimeout(searchTimer);
    refresh();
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

  async function saveVault(): Promise<boolean> {
    try {
      status = await api.vaultSave();
      return true;
    } catch (e) {
      setError(e);
      return false;
    }
  }

  async function lockNow() {
    if (settings.clear_clipboard_on_lock) {
      await clearClipboardNow();
    }
    try {
      await api.vaultLock();
    } catch (e) {
      setError(e);
      return;
    }
    unlocked = false;
    entries = [];
    groups = [];
    selectedGroup = null;
    selected = null;
    details = null;
    status = null;
    query = "";
    showSettings = false;
  }

  async function lockWithGuard() {
    if (!unlocked) return;
    if (status?.dirty) {
      if (
        confirm(
          "Le coffre contient des modifications non enregistrées.\nLes enregistrer avant de verrouiller ?",
        )
      ) {
        if (!(await saveVault())) return;
      } else if (
        !confirm(
          "Abandonner les modifications non enregistrées et verrouiller ?",
        )
      ) {
        return;
      }
    }
    await lockNow();
  }

  async function autoLock() {
    if (!unlocked) return;
    if (status?.dirty) {
      if (!(await saveVault())) return;
    }
    await lockNow();
  }

  function onSettingsUpdated(next: Settings) {
    settings = next;
    setClipboardClearSeconds(next.clipboard_clear_seconds);
    lastActivity = Date.now();
  }

  async function onVaultChanged() {
    await refresh();
    if (selected) {
      try {
        details = await api.entryGet(selected);
      } catch {
        selected = null;
        details = null;
      }
    }
  }

  async function selectFromAudit(uuid: string) {
    showSettings = false;
    selectedGroup = null;
    query = "";
    await refresh();
    await selectEntry(uuid);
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
        tags: details.info.tags,
        custom_fields: details.custom_fields,
        otp: details.otp,
        favorite: details.info.favorite,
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
      await api.entryUpdate(uuid, draft);
      // Le champ Groupe déplace réellement l'entrée (historique conservé).
      if (group !== previousGroup) {
        await api.entryMove(uuid, group);
      }
      editor = null;
      await refresh();
      await selectEntry(uuid);
    }
  }

  async function toggleFavorite() {
    if (!details) return;
    const current = details;
    try {
      await api.entryUpdate(current.info.uuid, {
        title: current.info.title,
        username: current.info.username,
        password: current.password,
        url: current.info.url,
        notes: current.notes,
        tags: current.info.tags,
        custom_fields: current.custom_fields,
        otp: current.otp,
        favorite: !current.info.favorite,
      });
      await refresh();
      details = await api.entryGet(current.info.uuid);
    } catch (e) {
      setError(e);
    }
  }

  async function restoreHistory(index: number) {
    if (!details) return;
    if (
      !confirm(
        "Restaurer cette version de l’entrée ?\nLa version actuelle sera conservée dans l’historique.",
      )
    ) {
      return;
    }
    try {
      const uuid = details.info.uuid;
      details = await api.entryRestoreHistory(uuid, index);
      await refresh();
    } catch (e) {
      setError(e);
    }
  }

  async function addAttachment() {
    if (!details) return;
    const source = await openDialog({
      title: "Choisir une pièce jointe",
      multiple: false,
    });
    if (typeof source !== "string") return;
    const name = source.split(/[\\/]/).pop() || "piece-jointe";
    try {
      const uuid = details.info.uuid;
      details = await api.entryAttachmentAdd(uuid, name, source);
      await refresh();
    } catch (e) {
      setError(e);
    }
  }

  async function exportAttachment(name: string) {
    if (!details) return;
    const target = await saveDialog({
      title: "Exporter la pièce jointe",
      defaultPath: name,
    });
    if (typeof target !== "string") return;
    try {
      await api.entryAttachmentExport(details.info.uuid, name, target);
    } catch (e) {
      setError(e);
    }
  }

  async function removeAttachment(name: string) {
    if (!details) return;
    if (!confirm(`Supprimer la pièce jointe « ${name} » ?`)) return;
    try {
      const uuid = details.info.uuid;
      details = await api.entryAttachmentRemove(uuid, name);
      await refresh();
    } catch (e) {
      setError(e);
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
      lastActivity = Date.now();
      await refresh();
    }}
  />
{:else}
  <div class="app">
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
          <span class="vault-card__title" title={status?.path}
            >{vaultName || "Coffre"}</span
          >
          <span class="vault-card__meta"
            >{status?.dirty ? "modifié · local" : "local · .kdbx"}</span
          >
        </div>
      </div>

      <nav class="nav" aria-label="Sections du coffre">
        <div class="nav__group">
          <p class="nav__label">Coffre</p>
          <button
            class="nav-item"
            class:is-active={selectedGroup === null}
            class:drop-hover={dropTarget === ""}
            type="button"
            title="Toutes les entrées"
            aria-pressed={selectedGroup === null}
            onclick={() => selectGroup(null)}
            ondragover={(e) => onGroupDragOver(e, "")}
            ondragleave={() => onGroupDragLeave("")}
            ondrop={(e) => onGroupDrop(e, "")}
          >
            <Icon name="grid" fill={selectedGroup === null} class="icon--sm" />
            <span class="nav-item__label">Toutes les entrées</span>
            <span class="nav-count">{entries.length}</span>
          </button>
          <button
            class="nav-item"
            type="button"
            title="Réglages & sécurité"
            aria-label="Réglages et sécurité du coffre"
            onclick={() => (showSettings = true)}
          >
            <Icon name="settings" class="icon--sm" />
            <span class="nav-item__label">Réglages &amp; sécurité</span>
          </button>
        </div>

        <div class="nav__group">
          <p class="nav__label">Dossiers</p>
          <div class="group-tree" aria-label="Dossiers du coffre">
            {#each groups as group (group.path)}
              {#if renamingPath === group.path}
                <div
                  class="group-row editing"
                  data-depth={Math.min(group.depth, 8)}
                >
                  <Icon name="folder" class="icon--sm" />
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
                  class:is-active={selectedGroup === group.path}
                  class:drop-hover={dropTarget === group.path}
                  data-depth={Math.min(group.depth, 8)}
                  title={group.name}
                  ondragover={(e) => onGroupDragOver(e, group.path)}
                  ondragleave={() => onGroupDragLeave(group.path)}
                  ondrop={(e) => onGroupDrop(e, group.path)}
                >
                  <button
                    class="group-main"
                    type="button"
                    onclick={() => selectGroup(group.path)}
                    aria-current={selectedGroup === group.path || undefined}
                    aria-label={`${group.name}, ${group.total_entries} entrée(s)`}
                  >
                    <Icon
                      name="folder"
                      fill={selectedGroup === group.path}
                      class="icon--sm"
                    />
                    <span class="group-name">{group.name}</span>
                    <span class="group-count">{group.total_entries}</span>
                  </button>
                  <span class="group-actions">
                    <button
                      class="icon-btn group-action"
                      type="button"
                      title="Renommer le dossier"
                      aria-label={`Renommer ${group.name}`}
                      onclick={() => startRenameGroup(group)}
                    >
                      <Icon name="edit" class="icon--sm" />
                    </button>
                    <button
                      class="icon-btn group-action danger"
                      type="button"
                      title="Supprimer le dossier"
                      aria-label={`Supprimer ${group.name}`}
                      onclick={() => deleteGroup(group)}
                    >
                      <Icon name="trash" class="icon--sm" />
                    </button>
                  </span>
                </div>
              {/if}
            {/each}

            {#if creatingGroup}
              <div
                class="group-row editing"
                data-depth={Math.min(creatingDepth, 8)}
              >
                <Icon name="folder" class="icon--sm" />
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
              <button class="nav-item new-group" type="button" onclick={startCreateGroup}>
                <Icon name="plus" class="icon--sm" />
                <span class="nav-item__label">Nouveau dossier</span>
              </button>
            {/if}
          </div>
        </div>
      </nav>

      <div class="sidebar__footer">
        <div class="local-note">
          <Icon name="shield-check" class="icon--sm" />
          <div>
            <strong>Chiffré localement</strong>
            <span>Aucune donnée ne quitte cet appareil.</span>
          </div>
        </div>
        <div class="sidebar__actions">
          <button
            class="btn btn--ghost btn--sm"
            type="button"
            title="Verrouiller le coffre"
            onclick={lockWithGuard}
          >
            <Icon name="lock" class="icon--sm" /><span>Verrouiller</span>
          </button>
          <SchemeSelect />
        </div>
      </div>
    </aside>

    <div class="workspace">
      <header class="topbar">
        <div class="topbar__left">
          <img
            class="topbar__brand"
            src="/logo/crypte-icon.svg"
            width="64"
            height="64"
            alt=""
          />
          <div class="topbar__title">
            <p class="topbar__eyebrow">Coffre personnel</p>
            <h1 class="topbar__heading" title={listTitle}>{listTitle}</h1>
          </div>
        </div>
        <div class="topbar__actions">
          <button
            class="btn btn--tonal btn--sm topbar__save"
            type="button"
            title="Enregistrer le coffre (Ctrl+S)"
            onclick={() => saveVault()}
            disabled={!status?.dirty}
          >
            <Icon name="check" class="icon--sm" />
            <span class="save-label"
              >{status?.dirty ? "Enregistrer" : "À jour"}</span
            >
          </button>
          <button
            class="btn btn--primary topbar__add"
            type="button"
            aria-label="Nouvelle entrée"
            title="Nouvelle entrée"
            onclick={openNew}
          >
            <Icon name="plus" class="icon--sm" />
            <span class="topbar__add-label">Nouvelle entrée</span>
          </button>
          <SchemeSelect class="topbar__theme" />
          <button
            class="icon-btn topbar__settings"
            type="button"
            aria-label="Réglages et sécurité"
            title="Réglages &amp; sécurité"
            onclick={() => (showSettings = true)}
          >
            <Icon name="settings" class="icon--sm" />
          </button>
          <button
            class="icon-btn topbar__lock"
            type="button"
            aria-label="Verrouiller le coffre"
            title="Verrouiller le coffre"
            onclick={lockWithGuard}
          >
            <Icon name="lock" class="icon--sm" />
          </button>
        </div>
      </header>

      {#if error}
        <div class="error-banner top-error" role="alert">
          <Icon name="alert" class="icon--sm" />
          <span class="top-error-text">{error}</span>
          <button
            class="icon-btn top-error-close"
            type="button"
            aria-label="Fermer le message"
            title="Fermer"
            onclick={() => (error = "")}
          >
            <Icon name="x" class="icon--sm" />
          </button>
        </div>
      {/if}

      <main class="main">
        <div class="vault-layout">
          <section class="list-pane" aria-label="Liste des entrées">
            <div class="list-toolbar">
              <label class="sr-only" for="vault-search"
                >Rechercher dans le coffre</label
              >
              <div class="search-field">
                <Icon name="search" class="icon--sm" />
                <input
                  id="vault-search"
                  type="search"
                  placeholder="Rechercher par nom, domaine ou compte"
                  autocomplete="off"
                  spellcheck="false"
                  bind:value={query}
                  oninput={onSearchInput}
                />
                {#if query}
                  <button
                    class="search-clear"
                    type="button"
                    aria-label="Effacer la recherche"
                    title="Effacer la recherche"
                    onclick={clearSearch}
                  >
                    <Icon name="x" class="icon--sm" />
                  </button>
                {/if}
              </div>
              <div class="list-meta">
                <p class="list-count" role="status" aria-live="polite">
                  {filteredEntries.length} entrée{filteredEntries.length > 1
                    ? "s"
                    : ""}{query ? ` pour « ${query} »` : ""}
                </p>
              </div>

              <!-- Contrôles de dossiers en vue étroite (la barre latérale est masquée) -->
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
                  class="icon-btn icon-btn--tonal"
                  type="button"
                  title="Nouveau dossier"
                  aria-label="Nouveau dossier"
                  onclick={startCreateGroup}
                >
                  <Icon name="plus" class="icon--sm" />
                </button>
                {#if selectedGroupInfo}
                  <button
                    class="icon-btn"
                    type="button"
                    title="Renommer le dossier"
                    aria-label={`Renommer ${selectedGroupInfo.name}`}
                    onclick={() => startRenameGroup(selectedGroupInfo)}
                  >
                    <Icon name="edit" class="icon--sm" />
                  </button>
                  <button
                    class="icon-btn danger"
                    type="button"
                    title="Supprimer le dossier"
                    aria-label={`Supprimer ${selectedGroupInfo.name}`}
                    onclick={() =>
                      selectedGroupInfo && deleteGroup(selectedGroupInfo)}
                  >
                    <Icon name="trash" class="icon--sm" />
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
                    class="icon-btn icon-btn--tonal"
                    type="button"
                    title="Créer"
                    aria-label="Créer le dossier"
                    onclick={commitCreateGroup}
                  >
                    <Icon name="check" class="icon--sm" />
                  </button>
                  <button
                    class="icon-btn"
                    type="button"
                    title="Annuler"
                    aria-label="Annuler"
                    onclick={() => (creatingGroup = false)}
                  >
                    <Icon name="x" class="icon--sm" />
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
                    class="icon-btn icon-btn--tonal"
                    type="button"
                    title="Renommer"
                    aria-label="Confirmer le renommage"
                    onclick={commitRenameGroup}
                  >
                    <Icon name="check" class="icon--sm" />
                  </button>
                  <button
                    class="icon-btn"
                    type="button"
                    title="Annuler"
                    aria-label="Annuler"
                    onclick={() => (renamingPath = null)}
                  >
                    <Icon name="x" class="icon--sm" />
                  </button>
                </div>
              {/if}
            </div>

            <EntryList
              entries={filteredEntries}
              {selected}
              onselect={selectEntry}
            />

            <div class="list-footer">
              <span class="list-footer__item">
                <Icon name="lock" class="icon--xs" />Chiffré localement
              </span>
              <span class="list-footer__item" title={status?.path}
                >{vaultName || "fichier .kdbx local"}</span
              >
            </div>
          </section>

          <div
            class="detail-scrim"
            class:is-open={narrow && details !== null}
            aria-hidden="true"
            onclick={backToList}
          ></div>

          <aside
            class="detail-pane"
            class:is-open={narrow && details !== null}
            aria-label="Détail de l’entrée"
          >
            {#if details}
              <EntryDetail
                {details}
                onedit={openEdit}
                ondelete={onDelete}
                onback={backToList}
                onfavorite={toggleFavorite}
                onrestorehistory={restoreHistory}
                onattachmentadd={addAttachment}
                onattachmentexport={exportAttachment}
                onattachmentremove={removeAttachment}
              />
            {:else}
              <div class="detail-sheet">
                <div class="detail-content">
                  <div class="detail-placeholder">
                    <span class="detail-placeholder__icon" aria-hidden="true">
                      <Icon name="key" class="icon--lg" />
                    </span>
                    <h3>Sélectionnez une entrée</h3>
                    <p>
                      Choisissez une entrée dans la liste pour afficher son
                      identifiant, son mot de passe et ses notes.
                    </p>
                    <button
                      class="btn btn--tonal"
                      type="button"
                      onclick={openNew}
                    >
                      <Icon name="plus" class="icon--sm" />Nouvelle entrée
                    </button>
                  </div>
                </div>
              </div>
            {/if}
          </aside>
        </div>
      </main>
    </div>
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

  {#if showSettings}
    <SettingsDialog
      {settings}
      vaultStatus={status}
      onclose={() => (showSettings = false)}
      onsettingsupdated={onSettingsUpdated}
      onvaultchanged={onVaultChanged}
      onselectentry={selectFromAudit}
    />
  {/if}
{/if}

<style>
  .app {
    display: grid;
    grid-template-columns: var(--sidebar-w) minmax(0, 1fr);
    height: 100vh;
    height: 100dvh;
    overflow: hidden;
    background: var(--surface);
    color: var(--on-surface);
  }

  /* -- Barre latérale ------------------------------------------------------- */

  .sidebar {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: 20px 16px 16px;
    overflow: hidden;
    background: var(--app-sidebar);
    border-right: 1px solid var(--app-border-soft);
  }

  .sidebar__brand {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 4px 8px 20px;
  }

  .brand-mark {
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: 11px;
    box-shadow: 0 2px 8px rgb(14 42 102 / 0.16);
  }

  .brand-copy {
    display: grid;
    gap: 1px;
    min-width: 0;
  }

  .brand-name {
    font-size: 21px;
    font-weight: 700;
    letter-spacing: -0.025em;
    line-height: 1.1;
  }

  .brand-sub {
    color: var(--on-surface-variant);
    font-size: 12px;
    line-height: 1.3;
  }

  .vault-card {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0 2px 20px;
    padding: 10px 12px;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--app-list) 70%, transparent);
  }

  .vault-card__icon {
    display: grid;
    width: 32px;
    height: 32px;
    flex: none;
    place-items: center;
    border-radius: 10px;
    background: var(--md-sys-color-primary-container);
    color: var(--on-primary-container);
  }

  .vault-card__text {
    display: grid;
    min-width: 0;
    line-height: 1.3;
  }

  .vault-card__title {
    overflow: hidden;
    font-size: 13px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .vault-card__meta {
    color: var(--on-surface-variant);
    font-size: 11px;
    white-space: nowrap;
  }

  .nav {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 18px;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
  }

  .nav::-webkit-scrollbar {
    display: none;
  }

  .nav__group {
    display: grid;
    gap: 4px;
  }

  .nav__label {
    padding: 0 12px 6px;
    color: var(--on-surface-variant);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.09em;
    text-transform: uppercase;
  }

  .nav-item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 44px;
    padding: 0 12px;
    border-radius: var(--radius-md);
    color: var(--on-surface-variant);
    font-size: 14px;
    font-weight: 500;
    text-align: left;
    transition:
      background-color 0.16s var(--ease),
      color 0.16s var(--ease);
  }

  .nav-item:hover {
    background: var(--app-hover);
    color: var(--on-surface);
  }

  .nav-item.is-active {
    background: var(--md-sys-color-primary-container);
    color: var(--on-primary-container);
    font-weight: 600;
  }

  .nav-item.drop-hover,
  .group-row.drop-hover {
    background: var(--md-sys-color-primary-container);
    color: var(--on-primary-container);
    box-shadow: inset 0 0 0 1px var(--md-sys-color-primary);
  }

  .nav-item__label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .nav-count {
    display: inline-grid;
    min-width: 24px;
    height: 22px;
    flex: none;
    place-items: center;
    padding: 0 7px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--on-surface) 8%, transparent);
    color: var(--on-surface-variant);
    font-size: 11px;
    font-weight: 700;
    line-height: 1;
  }

  .nav-item.is-active .nav-count {
    background: color-mix(in srgb, var(--on-primary-container) 14%, transparent);
    color: var(--on-primary-container);
  }

  .group-tree {
    display: grid;
    gap: 2px;
    min-height: 0;
  }

  .group-row {
    position: relative;
    display: flex;
    align-items: center;
    gap: 2px;
    padding-left: calc(var(--depth, 0) * 14px);
    border-radius: var(--radius-md);
    color: var(--on-surface-variant);
    transition:
      background-color 0.16s var(--ease),
      color 0.16s var(--ease);
  }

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
    background: var(--app-hover);
    color: var(--on-surface);
  }

  .group-row.is-active {
    background: var(--md-sys-color-primary-container);
    color: var(--on-primary-container);
  }

  .group-main {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: 1;
    min-width: 0;
    min-height: 40px;
    padding: 0 8px 0 12px;
    border-radius: var(--radius-md);
    color: inherit;
    font-size: 13px;
    font-weight: 500;
    text-align: left;
  }

  .group-row.is-active .group-main {
    font-weight: 600;
  }

  .group-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .group-count {
    color: inherit;
    font-size: 11px;
    font-weight: 600;
    opacity: 0.72;
  }

  .group-actions {
    display: none;
    align-items: center;
    gap: 0;
    padding-right: 4px;
  }

  .group-row:hover .group-actions,
  .group-row.is-active .group-actions,
  .group-row:focus-within .group-actions {
    display: flex;
  }

  .group-action {
    width: 28px;
    height: 28px;
    border-radius: 8px;
  }

  .group-action :global(.icon) {
    font-size: 16px;
  }

  .group-row.editing {
    gap: 8px;
    min-height: 40px;
    padding-right: 8px;
  }

  .group-row.editing :global(.icon) {
    margin-left: 12px;
  }

  .group-edit-input {
    flex: 1;
    min-width: 0;
    min-height: 32px;
    padding: 4px 10px;
    border: 1px solid var(--md-sys-color-outline);
    border-radius: var(--radius-sm);
    background: var(--md-sys-color-surface-container-lowest);
    color: var(--on-surface);
    font-size: 13px;
  }

  .group-edit-input:focus {
    border-color: var(--md-sys-color-primary);
    outline: none;
    box-shadow: 0 0 0 3px var(--app-ring);
  }

  .new-group {
    margin-top: 2px;
    border: 1px dashed var(--outline-variant);
  }

  .sidebar__footer {
    display: grid;
    gap: 10px;
    padding-top: 14px;
  }

  .local-note {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 11px 12px;
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--md-sys-color-success-container) 58%, transparent);
    color: var(--md-sys-color-on-success-container);
  }

  .local-note :global(.icon) {
    margin-top: 1px;
  }

  .local-note strong {
    display: block;
    font-size: 12px;
    font-weight: 700;
    line-height: 1.35;
  }

  .local-note span {
    display: block;
    font-size: 11px;
    line-height: 1.4;
    opacity: 0.86;
  }

  .sidebar__actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .sidebar__actions .btn {
    flex: 1;
  }

  /* -- Espace de travail ---------------------------------------------------- */

  .workspace {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  .topbar {
    position: relative;
    z-index: 20;
    display: flex;
    flex: none;
    align-items: center;
    gap: 16px;
    height: var(--topbar-h);
    padding: 0 24px;
    background: var(--app-topbar);
    border-bottom: 1px solid var(--app-border-soft);
  }

  .topbar__left {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    flex: 1;
  }

  .topbar__brand {
    display: none;
    width: 32px;
    height: 32px;
    flex: none;
    border-radius: 9px;
  }

  .topbar__title {
    display: grid;
    gap: 2px;
    min-width: 0;
  }

  .topbar__eyebrow {
    color: var(--on-surface-variant);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    line-height: 1.2;
  }

  .topbar__heading {
    overflow: hidden;
    font-size: 23px;
    font-weight: 700;
    letter-spacing: -0.025em;
    line-height: 1.2;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .topbar__actions {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: none;
  }

  :global(.topbar__theme),
  .topbar__lock,
  .topbar__settings {
    display: none;
  }

  .top-error {
    margin: 10px 16px 0;
  }

  .top-error-text {
    flex: 1;
    min-width: 0;
  }

  .top-error-close {
    width: 32px;
    height: 32px;
    margin: -4px -4px -4px 0;
    border-radius: 9px;
  }

  .main {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  .vault-layout {
    position: relative;
    display: grid;
    grid-template-columns: minmax(330px, 398px) minmax(0, 1fr);
    height: 100%;
    min-height: 0;
  }

  .list-pane {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--app-list);
    border-right: 1px solid var(--app-border-soft);
  }

  .list-toolbar {
    display: grid;
    gap: 12px;
    flex: none;
    padding: 18px 16px 12px;
  }

  .search-field {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 46px;
    padding: 0 6px 0 13px;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-md);
    background: var(--surface-container-low);
    color: var(--on-surface-variant);
    transition:
      border-color 0.16s var(--ease),
      box-shadow 0.16s var(--ease),
      background-color 0.16s var(--ease);
  }

  .search-field:focus-within {
    border-color: var(--md-sys-color-primary);
    background: var(--app-field);
    box-shadow: 0 0 0 3px var(--app-ring);
  }

  .search-field input {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: 0;
    outline: 0;
    background: transparent;
    color: var(--on-surface);
    font-size: 14px;
  }

  .search-field input::placeholder {
    color: var(--on-surface-variant);
    opacity: 0.82;
  }

  .search-field input::-webkit-search-cancel-button {
    display: none;
  }

  .search-clear {
    display: inline-grid;
    width: 36px;
    height: 36px;
    flex: none;
    place-items: center;
    border-radius: 10px;
    color: var(--on-surface-variant);
  }

  .search-clear:hover {
    background: var(--app-hover);
    color: var(--on-surface);
  }

  .list-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    min-height: 24px;
    padding: 0 4px;
  }

  .list-count {
    overflow: hidden;
    color: var(--on-surface-variant);
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.01em;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .list-pane > :global(nav) {
    flex: 1;
    min-height: 0;
  }

  .list-footer {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 11px 18px;
    border-top: 1px solid var(--app-border-soft);
    color: var(--on-surface-variant);
    font-size: 11px;
    line-height: 1.3;
  }

  .list-footer__item {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .detail-scrim {
    display: none;
  }

  .detail-pane {
    min-width: 0;
    min-height: 0;
    background: var(--app-detail);
  }

  .detail-sheet {
    position: relative;
    width: 100%;
    height: 100%;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 22px clamp(22px, 3.2vw, 40px) 48px;
    scrollbar-width: thin;
    scrollbar-color: var(--app-border) transparent;
  }

  .detail-content {
    width: 100%;
    max-width: 780px;
    margin: 0 auto;
  }

  .detail-placeholder {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    min-height: 60vh;
    padding: 32px 20px;
    text-align: center;
  }

  .detail-placeholder__icon {
    display: grid;
    width: 72px;
    height: 72px;
    place-items: center;
    border-radius: 24px;
    background: var(--md-sys-color-primary-container);
    color: var(--on-primary-container);
  }

  .detail-placeholder h3 {
    font-size: 21px;
    font-weight: 700;
    letter-spacing: -0.025em;
  }

  .detail-placeholder p {
    max-width: 340px;
    color: var(--on-surface-variant);
    font-size: 13.5px;
    line-height: 1.6;
  }

  /* Contrôles de dossiers en vue étroite */
  .narrow-group-controls,
  .narrow-group-form {
    display: none;
    align-items: center;
    gap: 6px;
  }

  .narrow-group-select {
    flex: 1;
    min-width: 0;
    height: 44px;
    padding: 0 12px;
    border: 1px solid var(--app-control-border);
    border-radius: var(--radius-md);
    background: var(--app-field);
    color: var(--on-surface);
    font-size: 13px;
    font-weight: 500;
  }

  .narrow-group-form .group-edit-input {
    min-height: 40px;
  }

  @media (max-width: 1240px) {
    :global(:root) {
      --sidebar-w: 232px;
    }

    .vault-layout {
      grid-template-columns: minmax(300px, 356px) minmax(0, 1fr);
    }
  }

  @media (max-width: 1080px) {
    :global(:root) {
      --sidebar-w: 76px;
    }

    .sidebar {
      align-items: center;
      padding: 18px 12px 14px;
    }

    .sidebar__brand {
      padding: 2px 0 16px;
    }

    .brand-copy,
    .vault-card__text,
    .nav-item__label,
    .nav__label,
    .local-note div,
    .sidebar__actions .btn span:not(.icon) {
      display: none;
    }

    .vault-card {
      width: 48px;
      height: 48px;
      justify-content: center;
      margin: 0 0 16px;
      padding: 0;
      border-radius: 15px;
    }

    .nav {
      width: 100%;
      align-items: center;
      gap: 14px;
    }

    .nav__group {
      width: 100%;
      justify-items: center;
      gap: 6px;
    }

    .nav-item {
      width: 48px;
      justify-content: center;
      padding: 0;
      border-radius: 15px;
    }

    .nav-item .nav-count {
      position: absolute;
      top: 2px;
      right: 2px;
      min-width: 18px;
      height: 18px;
      padding: 0 4px;
      font-size: 10px;
    }

    .group-tree {
      width: 100%;
      justify-items: center;
    }

    .group-row {
      width: 48px;
      padding-left: 0;
    }

    .group-main {
      justify-content: center;
      padding: 0;
      min-height: 48px;
      border-radius: 15px;
    }

    .group-name,
    .group-count,
    .group-actions {
      display: none;
    }

    .group-row.editing {
      display: none;
    }

    .new-group {
      width: 48px;
      min-height: 48px;
      border-radius: 15px;
    }

    .sidebar__footer {
      width: 100%;
      justify-items: center;
    }

    .local-note {
      width: 48px;
      height: 48px;
      align-items: center;
      justify-content: center;
      padding: 0;
      border-radius: 15px;
    }

    .local-note :global(.icon) {
      margin-top: 0;
    }

    .sidebar__actions {
      flex-direction: column;
      width: 100%;
    }

    .sidebar__actions .btn {
      width: 48px;
      flex: none;
      min-height: 48px;
      padding: 0;
      border-radius: 15px;
    }

    .sidebar__actions .btn span:not(.icon) {
      display: none;
    }

    .vault-layout {
      grid-template-columns: minmax(0, 1fr);
    }

    .detail-pane {
      position: fixed;
      inset: 0 0 0 auto;
      z-index: 60;
      width: min(520px, 100vw);
      transform: translateX(102%);
      visibility: hidden;
      box-shadow: -20px 0 60px rgb(4 8 20 / 0.28);
      transition:
        transform 0.26s var(--ease),
        visibility 0s linear 0.26s;
    }

    .detail-pane.is-open {
      transform: translateX(0);
      visibility: visible;
      transition:
        transform 0.26s var(--ease),
        visibility 0s linear 0s;
    }

    .detail-scrim {
      position: fixed;
      inset: 0;
      z-index: 55;
      display: block;
      background: rgb(4 8 20 / 0.5);
      opacity: 0;
      pointer-events: none;
      transition: opacity 0.2s var(--ease);
    }

    .detail-scrim.is-open {
      opacity: 1;
      pointer-events: auto;
    }

    .list-pane {
      border-right: 0;
    }
  }

  @media (max-width: 767px) {
    :global(:root) {
      --topbar-h: 60px;
    }

    .app {
      grid-template-columns: minmax(0, 1fr);
    }

    .sidebar {
      display: none;
    }

    .topbar {
      gap: 8px;
      padding: 0 12px;
    }

    .topbar__brand {
      display: block;
    }

    .topbar__eyebrow {
      display: none;
    }

    .topbar__heading {
      font-size: 18px;
      letter-spacing: -0.02em;
    }

    .topbar__actions {
      gap: 2px;
    }

    .topbar__add {
      width: 44px;
      padding: 0;
      flex: none;
    }

    .topbar__add-label,
    .save-label {
      display: none;
    }

    .topbar__save {
      width: 40px;
      min-height: 40px;
      padding: 0;
    }

    :global(.topbar__theme),
    .topbar__lock,
    .topbar__settings {
      display: inline-grid;
    }

    .topbar__save {
      display: inline-grid;
    }

    .list-toolbar {
      gap: 10px;
      padding: 12px 12px 10px;
    }

    .narrow-group-controls,
    .narrow-group-form {
      display: flex;
    }

    .detail-pane {
      width: 100vw;
      box-shadow: none;
    }

    .detail-sheet {
      padding: 12px 16px 28px;
    }

    .list-footer {
      padding: 10px 12px;
    }
  }

  @media (max-width: 420px) {
    .list-footer__item:last-child {
      display: none;
    }
  }
</style>
