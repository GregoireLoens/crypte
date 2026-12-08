<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "$lib/api";
  import { toggleTheme } from "$lib/theme";
  import type { EntryDetails, EntryDraft, EntryInfo, VaultStatus } from "$lib/types";
  import LockScreen from "$lib/components/LockScreen.svelte";
  import EntryList from "$lib/components/EntryList.svelte";
  import EntryDetail from "$lib/components/EntryDetail.svelte";
  import EntryEditor from "$lib/components/EntryEditor.svelte";

  let unlocked = $state(false);
  let status = $state<VaultStatus | null>(null);
  let entries = $state<EntryInfo[]>([]);
  let query = $state("");
  let selected = $state<string | null>(null);
  let details = $state<EntryDetails | null>(null);
  let error = $state("");

  // Éditeur
  let editor = $state<
    | null
    | { mode: "new"; group: string }
    | { mode: "edit"; uuid: string; initial: EntryDraft; group: string }
  >(null);

  let searchTimer: ReturnType<typeof setTimeout> | null = null;

  onMount(async () => {
    const s = await api.vaultStatus();
    if (s) {
      status = s;
      unlocked = true;
      await refresh();
    }
  });

  async function refresh() {
    try {
      entries = query ? await api.entriesSearch(query) : await api.entriesList();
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
    selected = null;
    details = null;
    status = null;
    query = "";
  }

  function openNew() {
    editor = { mode: "new", group: "" };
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
      // En édition, les champs vides deviennent des chaînes vides
      // (le `None` signifierait « conserver la valeur existante »).
      await api.entryUpdate(uuid, {
        title: draft.title,
        username: draft.username ?? "",
        password: draft.password ?? "",
        url: draft.url ?? "",
        notes: draft.notes ?? "",
      });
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
  <div class="app">
    <header class="topbar">
      <span class="brand">🔐 Crypte</span>
      <span class="muted file" title={status?.path}>
        {status?.path ?? ""}
        {#if status?.dirty}<span class="dirty-dot" title="Modifications non enregistrées">●</span>{/if}
      </span>
      <div class="spacer"></div>
      <button class="ghost" onclick={toggleTheme} title="Thème">◐</button>
      <button onclick={saveVault} disabled={!status?.dirty}>Enregistrer</button>
      <button class="danger" onclick={lock}>Verrouiller</button>
    </header>

    {#if error}
      <div class="error-banner top-error">
        {error}
        <button class="ghost" onclick={() => (error = "")}>✕</button>
      </div>
    {/if}

    <div class="content">
      <aside class="sidebar">
        <div class="sidebar-tools">
          <div class="search">
            <input
              type="search"
              placeholder="Rechercher…"
              bind:value={query}
              oninput={onSearchInput}
            />
          </div>
          <button class="primary" onclick={openNew} title="Nouvelle entrée">+ Nouveau</button>
        </div>
        <EntryList {entries} {selected} onselect={selectEntry} />
      </aside>

      <main class="main">
        {#if details}
          <EntryDetail {details} onedit={openEdit} ondelete={onDelete} />
        {:else}
          <p class="muted placeholder">Sélectionnez une entrée, ou créez-en une nouvelle.</p>
        {/if}
      </main>
    </div>
  </div>

  {#if editor}
    <EntryEditor
      title={editor.mode === "new" ? "Nouvelle entrée" : "Modifier l'entrée"}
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
  }

  .topbar {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.6rem 1rem;
    border-bottom: 1px solid var(--border);
    background: var(--bg-panel);
  }

  .brand {
    font-weight: 700;
  }

  .file {
    font-size: 0.8rem;
    max-width: 40%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dirty-dot {
    color: var(--accent);
  }

  .spacer {
    flex: 1;
  }

  .top-error {
    margin: 0.6rem 1rem 0;
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .content {
    flex: 1;
    display: grid;
    grid-template-columns: 300px 1fr;
    gap: 0.8rem;
    padding: 0.8rem;
    min-height: 0;
  }

  .sidebar {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    min-height: 0;
  }

  .sidebar-tools {
    display: flex;
    gap: 0.5rem;
  }

  .sidebar-tools .search {
    flex: 1;
  }

  .sidebar :global(nav) {
    flex: 1;
    min-height: 0;
  }

  .main {
    min-height: 0;
    display: flex;
  }

  .main > :global(section) {
    flex: 1;
  }

  .placeholder {
    margin: auto;
    text-align: center;
  }
</style>