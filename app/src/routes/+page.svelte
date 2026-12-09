<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "$lib/api";
  import type { EntryDetails, EntryDraft, EntryInfo, VaultStatus } from "$lib/types";
  import Icon from "$lib/components/Icon.svelte";
  import LockScreen from "$lib/components/LockScreen.svelte";
  import SchemeSelect from "$lib/components/SchemeSelect.svelte";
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

  const vaultName = $derived(
    status ? (status.path.split(/[\\/]/).pop() ?? status.path) : "",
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

  function selectAll() {
    selected = null;
    details = null;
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
      <div class="brand">
        <img
          class="mark-light"
          src="/logo/crypte-icon.svg"
          alt=""
          aria-hidden="true"
          width="18"
          height="18"
        />
        <img
          class="mark-dark"
          src="/logo/crypte-icon-monochrome-inverse.svg"
          alt=""
          aria-hidden="true"
          width="18"
          height="18"
        />
        <span class="brand-name">Crypte</span>
      </div>
      <span class="sep" aria-hidden="true"></span>
      <span class="window-title" title={status?.path}>
        {vaultName} — {entries.length} entrée{entries.length > 1 ? "s" : ""}
      </span>
      <div class="spacer"></div>
      <SchemeSelect />
      <button class="btn filled compact" onclick={saveVault} disabled={!status?.dirty}>
        <Icon name="check" />Enregistrer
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
        <button class="rail-item active" onclick={selectAll}>
          <Icon name="grid" /><span>Toutes les entrées</span>
        </button>
        <button class="rail-item" onclick={openNew}>
          <Icon name="plus" /><span>Nouvelle entrée</span>
        </button>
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
            <h2 class="list-title">Coffre</h2>
            <p class="list-count">
              {entries.length} entrée{entries.length > 1 ? "s" : ""} · chiffré
            </p>
          </div>
          <button
            class="icon-btn filled-icon"
            title="Nouvelle entrée"
            aria-label="Nouvelle entrée"
            onclick={openNew}
          >
            <Icon name="plus" />
          </button>
        </div>
        <div class="search-field">
          <Icon name="search" />
          <input
            type="search"
            aria-label="Rechercher dans le coffre"
            placeholder="Rechercher dans le coffre…"
            bind:value={query}
            oninput={onSearchInput}
          />
        </div>
        <EntryList {entries} {selected} onselect={selectEntry} />
      </section>

      <main class="detail-col">
        {#if details}
          <EntryDetail {details} onedit={openEdit} ondelete={onDelete} />
        {:else}
          <div class="placeholder">
            <img src="/logo/crypte-icon.svg" alt="" aria-hidden="true" width="48" height="48" />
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
      <span><Icon name="shield" class="icon-sm" />Zero-knowledge · KDBX local</span>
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
    background: var(--surface);
  }

  /* Barre de titre (mock .window-chrome) */
  .topbar {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 48px;
    padding: 6px 14px;
    border-bottom: 1px solid var(--outline-variant);
    background: var(--surface-container-low);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    font-size: 0.82rem;
    font-weight: 600;
  }

  .brand img {
    width: 18px;
    height: 18px;
  }

  .mark-dark {
    display: none;
  }

  :global([data-mode="dark"]) .mark-light {
    display: none;
  }

  :global([data-mode="dark"]) .mark-dark {
    display: block;
  }

  .sep {
    width: 1px;
    height: 14px;
    background: var(--outline-variant);
  }

  .window-title {
    overflow: hidden;
    color: var(--on-surface-variant);
    font-size: 0.78rem;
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
    color: var(--on-surface-variant);
    font-family: var(--font-mono);
    font-size: 0.62rem;
    letter-spacing: 0.12em;
    text-transform: uppercase;
  }

  .rail-item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 38px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--on-surface-variant);
    font-size: 0.85rem;
    text-align: left;
    transition:
      background var(--duration) var(--ease),
      color var(--duration) var(--ease);
  }

  .rail-item :global(.icon) {
    width: 17px;
    height: 17px;
  }

  .rail-item:hover {
    background: color-mix(in srgb, var(--on-surface) 6%, transparent);
    color: var(--on-surface);
  }

  .rail-item.active {
    background: var(--primary-container);
    color: var(--on-primary-container);
    font-weight: 600;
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
    color: var(--on-surface-variant);
    font-family: var(--font-mono);
    font-size: 0.58rem;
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
    min-height: 36px;
    margin-bottom: 4px;
    border: 1px solid var(--outline);
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--primary);
    font-size: 0.78rem;
    font-weight: 600;
    transition: background var(--duration) var(--ease);
  }

  .rail-lock:hover {
    background: color-mix(in srgb, var(--primary) 8%, transparent);
  }

  .rail-lock :global(.icon) {
    width: 15px;
    height: 15px;
  }

  .list-col {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    border-right: 1px solid var(--outline-variant);
    background: var(--surface);
  }

  .list-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 16px 16px 6px;
  }

  .list-title {
    margin: 0;
    font-size: 1.1rem;
    font-weight: 600;
    line-height: 1.1;
    letter-spacing: -0.02em;
  }

  .list-count {
    margin: 4px 0 0;
    color: var(--on-surface-variant);
    font-size: 0.72rem;
  }

  .search-field {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
    margin: 6px 16px 10px;
    padding: 0 10px;
    border: 1px solid var(--outline-variant);
    border-radius: var(--radius-sm);
    background: var(--surface-container-lowest);
    color: var(--on-surface-variant);
    transition:
      border-color var(--duration) var(--ease),
      box-shadow var(--duration) var(--ease);
  }

  .search-field:focus-within {
    border-color: var(--primary);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--primary) 18%, transparent);
  }

  .search-field :global(.icon) {
    width: 15px;
    height: 15px;
  }

  .search-field input {
    width: 100%;
    min-width: 0;
    min-height: 0;
    padding: 0;
    border: 0;
    outline: 0;
    background: transparent;
    font-size: 0.85rem;
  }

  .search-field input:focus {
    border-color: transparent;
    box-shadow: none;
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

  /* Barre de statut (mock .window-status) */
  .statusbar {
    display: flex;
    align-items: center;
    gap: 18px;
    min-height: 34px;
    padding: 0 16px;
    border-top: 1px solid var(--outline-variant);
    background: var(--surface-container-low);
    color: var(--on-surface-variant);
    font-family: var(--font-mono);
    font-size: 0.65rem;
  }

  .statusbar span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .statusbar :global(.icon) {
    width: 12px;
    height: 12px;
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

  /* Fenêtres étroites : le rail passe en mode icônes seules. */
  @media (max-width: 980px) {
    .content {
      grid-template-columns: 176px minmax(250px, 320px) minmax(0, 1fr);
    }
  }

  @media (max-width: 820px) {
    .content {
      grid-template-columns: 58px minmax(220px, 300px) minmax(0, 1fr);
    }

    .rail-label,
    .rail-note,
    .rail-item span,
    .rail-lock span {
      display: none;
    }

    .rail-item,
    .rail-lock {
      justify-content: center;
      padding: 0;
    }
  }
</style>
