<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
  import * as api from "#lib/api.ts";
  import { errorMessage } from "#lib/errors.ts";
  import type {
    AuditState,
    EntryDetails,
    EntryDraft,
    EntryInfo,
    GroupInfo,
    Settings,
    VaultStatus,
  } from "#lib/types.ts";
  import { clearClipboardNow, setClipboardClearSeconds } from "#lib/clipboard.ts";
  import { currentScheme, setScheme } from "#lib/theme.ts";
  import Icon from "#lib/components/Icon.svelte";
  import LockScreen from "#lib/components/LockScreen.svelte";
  import ThemeToggle from "#lib/components/ThemeToggle.svelte";
  import EntryList from "#lib/components/EntryList.svelte";
  import EntryDetail from "#lib/components/EntryDetail.svelte";
  import EntryEditor from "#lib/components/EntryEditor.svelte";
  import GeneratorView from "#lib/components/GeneratorView.svelte";
  import SettingsView from "#lib/components/SettingsView.svelte";
  import CommandPalette from "#lib/components/CommandPalette.svelte";

  type View = "vault" | "generator" | "settings";
  type Filter = "all" | "favorites" | "review" | "recent";
  type ToastMessage = { message: string; icon?: string; error?: boolean };
  type SearchState =
    | { status: "idle" }
    | { status: "loading"; query: string }
    | { status: "ready"; query: string; results: EntryInfo[] }
    | { status: "error"; query: string; message: string };

  const FILTERS: Filter[] = ["all", "favorites", "review", "recent"];
  const FILTER_TITLES: Record<Filter, string> = {
    all: "Toutes les entrées",
    favorites: "Favoris",
    review: "À vérifier",
    recent: "Récents",
  };
  const RECENT_WINDOW_SECONDS = 14 * 24 * 60 * 60;

  let unlocked = $state(false);
  let status = $state<VaultStatus | null>(null);
  // `entries` est toujours le coffre complet ; seule la liste dérivée est filtrée.
  let entries = $state<EntryInfo[]>([]);
  let groups = $state<GroupInfo[]>([]);
  let auditState = $state<AuditState>({ status: "idle" });
  let searchState = $state<SearchState>({ status: "idle" });
  let selectedGroup = $state<string | null>(null);
  let query = $state("");
  let filter = $state<Filter>("all");
  let view = $state<View>("vault");
  let selected = $state<string | null>(null);
  let details = $state<EntryDetails | null>(null);
  let error = $state("");
  let settings = $state<Settings>({
    clipboard_clear_seconds: 20,
    auto_lock_minutes: 5,
    clear_clipboard_on_lock: true,
  });
  let paletteOpen = $state(false);
  let toast = $state<ToastMessage | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | null = null;
  let searchTimer: ReturnType<typeof setTimeout> | null = null;
  let lastActivity = Date.now();
  let unlistenClose: (() => void) | null = null;
  let narrow = $state(false);
  let detailOpen = $state(false);
  let generatorTarget = $state("");

  // Invalide les réponses asynchrones après un verrouillage ou un démontage.
  let sessionId = $state(0);
  let pageActive = true;
  let locking = $state(false);
  let refreshRequest = 0;
  let searchRequest = 0;
  let auditRequest = 0;
  let detailsRequest = 0;

  // Création / renommage inline d'un dossier dans la barre latérale.
  let creatingGroup = $state(false);
  let creatingDepth = $state(0);
  let newGroupName = $state("");
  let renamingPath = $state<string | null>(null);
  let renamingName = $state("");
  let dropTarget = $state<string | null>(null);

  // Éditeur
  let editor = $state<
    | null
    | { mode: "new"; group: string }
    | { mode: "edit"; uuid: string; initial: EntryDraft; group: string }
  >(null);

  const vaultName = $derived(
    status ? (status.path.split(/[\\/]/).pop() ?? status.path) : "",
  );
  const vaultInitials = $derived(
    (vaultName.replace(/\.kdbx$/i, "").slice(0, 2) || "CR").toUpperCase(),
  );

  const listTitle = $derived(
    view === "generator"
      ? "Générateur de mots de passe"
      : view === "settings"
        ? "Réglages"
        : selectedGroup !== null
          ? (selectedGroup.split("/").pop() ?? selectedGroup)
          : FILTER_TITLES[filter],
  );
  const eyebrow = $derived(view === "vault" ? "Coffre personnel" : "Outils");
  const selectedGroupInfo = $derived(
    groups.find((group) => group.path === selectedGroup) ?? null,
  );
  const auditReport = $derived(
    auditState.status === "ready" ? auditState.report : null,
  );
  const searchResults = $derived(
    searchState.status === "ready" && searchState.query === query.trim()
      ? searchState.results
      : null,
  );
  const searchReady = $derived(
    query.trim().length > 0 && searchResults !== null,
  );
  const searchFailed = $derived(
    query.trim().length > 0 &&
      searchState.status === "error" &&
      searchState.query === query.trim(),
  );

  const reviewMap = $derived.by(() => {
    const map = new Map<string, { title: string; text: string }>();
    const report = auditReport;
    if (!report) return map;
    for (const entry of report.weak) {
      map.set(entry.uuid, {
        title: "Mot de passe faible",
        text: "Ce mot de passe est facile à deviner. Générez-en un plus robuste et unique pour cette entrée.",
      });
    }
    for (const group of report.reused) {
      const names = group.entries.map((entry) => `« ${entry.title} »`);
      for (const entry of group.entries) {
        const others = group.entries
          .filter((other) => other.uuid !== entry.uuid)
          .map((other) => `« ${other.title} »`);
        const list =
          others.length <= 1
            ? others[0]
            : `${others.slice(0, -1).join(", ")} et ${others[others.length - 1]}`;
        map.set(entry.uuid, {
          title: "Mot de passe réutilisé",
          text: `Ce mot de passe est aussi utilisé pour ${list || names.join(", ")}. Un mot de passe unique par service est recommandé.`,
        });
      }
    }
    for (const entry of report.old) {
      if (!map.has(entry.uuid)) {
        map.set(entry.uuid, {
          title: "Mot de passe ancien",
          text: "Ce mot de passe n’a pas été modifié depuis plus de 180 jours. Envisagez de le renouveler.",
        });
      }
    }
    return map;
  });

  const reviewIds = $derived(new Set(reviewMap.keys()));
  const favoritesCount = $derived(entries.filter((entry) => entry.favorite).length);
  const reviewCount = $derived(
    entries.filter((entry) => reviewIds.has(entry.uuid)).length,
  );

  const filteredEntries = $derived.by(() => {
    let list = query.trim() ? (searchResults ?? []) : entries;
    if (selectedGroup !== null) {
      list = list.filter(
        (entry) =>
          entry.group === selectedGroup ||
          entry.group.startsWith(selectedGroup + "/"),
      );
    }
    if (filter === "favorites") {
      list = list.filter((entry) => entry.favorite);
    } else if (filter === "review") {
      list = list.filter((entry) => reviewIds.has(entry.uuid));
    } else if (filter === "recent") {
      const threshold = Date.now() / 1000 - RECENT_WINDOW_SECONDS;
      list = list
        .filter((entry) => (entry.last_modified ?? 0) >= threshold)
        .slice()
        .sort((a, b) => (b.last_modified ?? 0) - (a.last_modified ?? 0));
    }
    return list;
  });

  const currentReview = $derived(
    details ? (reviewMap.get(details.info.uuid) ?? null) : null,
  );

  const listSummary = $derived.by(() => {
    const count = filteredEntries.length;
    const plural = count > 1 ? "entrées" : "entrée";
    if (query.trim()) {
      if (searchFailed) return "Recherche indisponible";
      if (!searchReady) return "Recherche en cours…";
      return `${count} résultat${count > 1 ? "s" : ""} pour « ${query.trim()} »`;
    }
    if (filter === "favorites" && selectedGroup === null) {
      return `${count} favori${count > 1 ? "s" : ""}`;
    }
    if (filter === "review" && selectedGroup === null) {
      return `${count} ${plural} à vérifier`;
    }
    if (filter === "recent" && selectedGroup === null) {
      return count > 1 ? `${count} entrées récentes` : `${count} entrée récente`;
    }
    return `${count} ${plural}`;
  });

  const emptyState = $derived.by(() => {
    if (query.trim()) {
      if (searchFailed) {
        return {
          icon: "error",
          title: "Recherche indisponible",
          text: searchState.status === "error" ? searchState.message : "",
          label: "Réessayer",
          action: "retry-search" as const,
        };
      }
      if (!searchReady) {
        return {
          icon: "search",
          title: "Recherche en cours…",
          text: `Recherche de « ${query.trim()} » dans le coffre.`,
          label: "Annuler",
          action: "clear-search" as const,
        };
      }
      return {
        icon: "search_off",
        title: "Aucun résultat",
        text: `Rien ne correspond à « ${query.trim()} » dans cette vue. Essayez un autre nom, domaine ou identifiant.`,
        label: "Effacer la recherche",
        action: "clear-search" as const,
      };
    }
    if (entries.length === 0) {
      return {
        icon: "lock",
        title: "Votre coffre est vide",
        text: "Ajoutez votre première entrée pour commencer.",
        label: "Ajouter une entrée",
        action: "add" as const,
      };
    }
    if (filter === "favorites" && selectedGroup === null) {
      return {
        icon: "star",
        title: "Aucun favori",
        text: "Ajoutez une étoile à une entrée pour la retrouver ici en un clin d’œil.",
        label: "Voir toutes les entrées",
        action: "show-all" as const,
      };
    }
    if (filter === "review" && selectedGroup === null) {
      switch (auditState.status) {
        case "idle":
          return {
            icon: "shield",
            title: "Analyse à lancer",
            text: "Analysez localement les mots de passe de ce coffre.",
            label: "Lancer l’analyse",
            action: "retry-audit" as const,
          };
        case "loading":
          return {
            icon: "shield",
            title: "Analyse en cours…",
            text: "Les mots de passe sont analysés localement.",
            label: "Voir toutes les entrées",
            action: "show-all" as const,
          };
        case "error":
          return {
            icon: "error",
            title: "Analyse impossible",
            text: auditState.message,
            label: "Réessayer",
            action: "retry-audit" as const,
          };
        case "ready":
          return {
            icon: "verified_user",
            title: "Tout est en ordre",
            text: "Aucun mot de passe faible ou réutilisé dans ce coffre.",
            label: "Voir toutes les entrées",
            action: "show-all" as const,
          };
      }
    }
    if (filter === "recent" && selectedGroup === null) {
      return {
        icon: "history",
        title: "Aucune entrée récente",
        text: "Les entrées modifiées au cours des 14 derniers jours apparaîtront ici.",
        label: "Voir toutes les entrées",
        action: "show-all" as const,
      };
    }
    if (selectedGroup !== null) {
      return {
        icon: "folder",
        title: "Dossier vide",
        text: "Aucune entrée ne correspond à ce dossier et à ce filtre.",
        label: "Voir toutes les entrées",
        action: "show-all" as const,
      };
    }
    return {
      icon: "search_off",
      title: "Aucune entrée",
      text: "Ajoutez une entrée ou modifiez votre recherche.",
      label: "Ajouter une entrée",
      action: "add" as const,
    };
  });

  function setError(e: unknown) {
    error = errorMessage(e);
  }

  function sessionIsCurrent(token: number): boolean {
    return pageActive && token === sessionId;
  }

  function showToast(
    message: string,
    options: { icon?: string; error?: boolean } = {},
  ) {
    toast = { message, icon: options.icon ?? "check_circle", error: options.error };
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = null), 3600);
  }

  async function loadAudit(token = sessionId) {
    const request = ++auditRequest;
    if (!sessionIsCurrent(token)) return;
    auditState = { status: "loading" };
    try {
      const report = await api.vaultAudit();
      if (!sessionIsCurrent(token) || request !== auditRequest) return;
      auditState = { status: "ready", report };
    } catch (e) {
      if (!sessionIsCurrent(token) || request !== auditRequest) return;
      auditState = { status: "error", message: errorMessage(e) };
    }
  }

  async function runSearch(token = sessionId) {
    const normalizedQuery = query.trim();
    const request = ++searchRequest;
    if (!normalizedQuery) {
      searchState = { status: "idle" };
      return;
    }
    if (!sessionIsCurrent(token)) return;
    searchState = { status: "loading", query: normalizedQuery };
    try {
      const results = await api.entriesSearch(normalizedQuery);
      if (
        !sessionIsCurrent(token) ||
        request !== searchRequest ||
        query.trim() !== normalizedQuery
      ) {
        return;
      }
      searchState = { status: "ready", query: normalizedQuery, results };
    } catch (e) {
      if (
        !sessionIsCurrent(token) ||
        request !== searchRequest ||
        query.trim() !== normalizedQuery
      ) {
        return;
      }
      searchState = {
        status: "error",
        query: normalizedQuery,
        message: errorMessage(e),
      };
      setError(e);
    }
  }

  async function refresh() {
    const token = sessionId;
    const request = ++refreshRequest;
    try {
      const [nextEntries, nextGroups, nextStatus] = await Promise.all([
        api.entriesList(),
        api.groupsList(),
        api.vaultStatus(),
      ]);
      if (!sessionIsCurrent(token) || request !== refreshRequest) return;
      entries = nextEntries;
      groups = nextGroups;
      status = nextStatus;
      if (selected && !entries.some((entry) => entry.uuid === selected)) {
        selected = null;
        details = null;
      }
      if (!query.trim()) {
        searchRequest += 1;
        searchState = { status: "idle" };
      }
      await Promise.all([
        loadAudit(token),
        query.trim() ? runSearch(token) : Promise.resolve(),
      ]);
    } catch (e) {
      if (sessionIsCurrent(token) && request === refreshRequest) setError(e);
    }
  }

  async function loadDetails(uuid: string) {
    const token = sessionId;
    const request = ++detailsRequest;
    try {
      const loaded = await api.entryGet(uuid);
      if (
        !sessionIsCurrent(token) ||
        request !== detailsRequest ||
        selected !== uuid
      ) {
        return;
      }
      details = loaded;
    } catch (e) {
      if (
        sessionIsCurrent(token) &&
        request === detailsRequest &&
        selected === uuid
      ) {
        setError(e);
      }
    }
  }

  async function selectEntry(uuid: string, openDetail = true) {
    error = "";
    selected = uuid;
    details = null;
    if (narrow && openDetail) detailOpen = true;
    await loadDetails(uuid);
  }

  function backToList() {
    detailOpen = false;
  }

  // Sélection automatique de la première entrée visible (comme le prototype).
  $effect(() => {
    if (!unlocked || locking) return;
    // Ne pas effacer la sélection pendant le debounce ou une recherche active.
    if (query.trim() && !searchReady && !searchFailed) return;
    const list = filteredEntries;
    if (list.length === 0) {
      if (selected !== null || details !== null) {
        selected = null;
        details = null;
        detailOpen = false;
      }
      return;
    }
    if (selected && list.some((entry) => entry.uuid === selected)) return;
    const first = list[0];
    selected = first.uuid;
    details = null;
    void loadDetails(first.uuid);
  });

  function markActivity() {
    lastActivity = Date.now();
  }

  onMount(async () => {
    const token = ++sessionId;
    try {
      const nextSettings = await api.settingsGet();
      if (!sessionIsCurrent(token)) return;
      settings = nextSettings;
      setClipboardClearSeconds(settings.clipboard_clear_seconds);
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
    }
    try {
      const currentStatus = await api.vaultStatus();
      if (!sessionIsCurrent(token)) return;
      if (currentStatus) {
        status = currentStatus;
        unlocked = true;
        lastActivity = Date.now();
        await refresh();
      }
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
    }
  });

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

    const mq = window.matchMedia("(max-width: 1080px)");
    const updateNarrow = () => {
      narrow = mq.matches;
      if (!narrow) detailOpen = false;
    };
    updateNarrow();
    mq.addEventListener("change", updateNarrow);

    const windowListener = (async () => {
      try {
        const appWindow = getCurrentWindow();
        const unlisten = await appWindow.onCloseRequested(async (event) => {
          if (!unlocked || !status?.dirty) return;
          if (
            confirm(
              "Le coffre contient des modifications non enregistrées.\nLes enregistrer avant de fermer ?",
            )
          ) {
            const saved = await saveVault();
            if (!saved) event.preventDefault();
          } else if (
            !confirm("Fermer sans enregistrer ? Les modifications seront perdues.")
          ) {
            event.preventDefault();
          }
        });
        if (!pageActive) {
          unlisten();
          return;
        }
        unlistenClose = unlisten;
      } catch {
        // API fenêtre indisponible (tests navigateur).
      }
    })();
    void windowListener;

    return () => {
      for (const name of events) {
        window.removeEventListener(name, markActivity);
      }
      clearInterval(idleTimer);
      mq.removeEventListener("change", updateNarrow);
      unlistenClose?.();
      unlistenClose = null;
      if (toastTimer) clearTimeout(toastTimer);
    };
  });
  onDestroy(() => {
    pageActive = false;
    sessionId += 1;
    refreshRequest += 1;
    searchRequest += 1;
    auditRequest += 1;
    detailsRequest += 1;
    if (searchTimer) clearTimeout(searchTimer);
    if (toastTimer) clearTimeout(toastTimer);
    searchTimer = null;
    toastTimer = null;
    unlistenClose?.();
    unlistenClose = null;
  });

  function onSearchInput() {
    const normalizedQuery = query.trim();
    searchRequest += 1;
    if (searchTimer) {
      clearTimeout(searchTimer);
      searchTimer = null;
    }
    if (!normalizedQuery) {
      searchState = { status: "idle" };
      return;
    }
    // Invalide immédiatement les anciens résultats pendant le debounce.
    searchState = { status: "loading", query: normalizedQuery };
    searchTimer = setTimeout(() => {
      searchTimer = null;
      view = "vault";
      void runSearch();
    }, 200);
  }

  function clearSearch() {
    query = "";
    searchRequest += 1;
    if (searchTimer) {
      clearTimeout(searchTimer);
      searchTimer = null;
    }
    searchState = { status: "idle" };
  }

  async function setFilter(next: Filter) {
    filter = next;
    view = "vault";
    selectedGroup = null;
    detailOpen = false;
    paletteOpen = false;
    if (query) clearSearch();
  }

  function setView(next: View) {
    view = next;
    detailOpen = false;
    paletteOpen = false;
  }

  function toggleTheme() {
    setScheme(currentScheme() === "encre" ? "calcaire" : "encre");
  }

  function selectGroup(path: string | null) {
    selectedGroup = path;
    filter = "all";
    view = "vault";
    detailOpen = false;
  }

  function startCreateGroup() {
    creatingDepth =
      selectedGroup === null
        ? 0
        : (groups.find((group) => group.path === selectedGroup)?.depth ?? 0) + 1;
    newGroupName = "";
    creatingGroup = true;
  }

  async function commitCreateGroup() {
    if (!creatingGroup) return;
    creatingGroup = false;
    const name = newGroupName.trim();
    if (!name) return;
    const path = selectedGroup ? `${selectedGroup}/${name}` : name;
    const token = sessionId;
    try {
      await api.groupCreate(path);
      if (!sessionIsCurrent(token)) return;
      await refresh();
      if (!sessionIsCurrent(token)) return;
      selectGroup(path);
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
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
    const token = sessionId;
    try {
      await api.groupRename(path, name);
      if (!sessionIsCurrent(token)) return;
      const parent = path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "";
      const newPath = parent ? `${parent}/${name}` : name;
      if (selectedGroup === path || selectedGroup?.startsWith(path + "/")) {
        selectedGroup = newPath + (selectedGroup.slice(path.length) || "");
      }
      await refresh();
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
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
    const token = sessionId;
    try {
      await api.groupDelete(group.path);
      if (!sessionIsCurrent(token)) return;
      if (
        selectedGroup === group.path ||
        selectedGroup?.startsWith(group.path + "/")
      ) {
        selectedGroup = null;
      }
      await refresh();
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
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
    const token = sessionId;
    try {
      await api.entryMove(uuid, path);
      if (!sessionIsCurrent(token)) return;
      await refresh();
      if (!sessionIsCurrent(token)) return;
      if (uuid === selected) await loadDetails(uuid);
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
    }
  }

  async function saveVault(): Promise<boolean> {
    const token = sessionId;
    try {
      const nextStatus = await api.vaultSave();
      if (!sessionIsCurrent(token)) return false;
      status = nextStatus;
      showToast("Coffre enregistré", { icon: "check_circle" });
      return true;
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
      return false;
    }
  }

  async function createBackupQuick() {
    const token = sessionId;
    try {
      const created = await api.vaultBackupCreate();
      if (!sessionIsCurrent(token)) return;
      await refresh();
      if (!sessionIsCurrent(token)) return;
      showToast(`Sauvegarde créée : ${created.name}`, { icon: "backup" });
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
    }
  }

  function purgeSessionState() {
    if (searchTimer) clearTimeout(searchTimer);
    if (toastTimer) clearTimeout(toastTimer);
    searchTimer = null;
    toastTimer = null;
    refreshRequest += 1;
    searchRequest += 1;
    auditRequest += 1;
    detailsRequest += 1;

    entries = [];
    searchState = { status: "idle" };
    groups = [];
    auditState = { status: "idle" };
    selectedGroup = null;
    selected = null;
    details = null;
    status = null;
    query = "";
    filter = "all";
    view = "vault";
    paletteOpen = false;
    detailOpen = false;
    editor = null;
    generatorTarget = "";
    creatingGroup = false;
    creatingDepth = 0;
    newGroupName = "";
    renamingPath = null;
    renamingName = "";
    dropTarget = null;
    toast = null;
    error = "";
  }

  async function lockNow() {
    if (!unlocked || locking) return;
    locking = true;
    // Invalide immédiatement les lectures pendant la transition vers Tauri.
    const token = ++sessionId;
    try {
      if (settings.clear_clipboard_on_lock) {
        await clearClipboardNow();
      }
      await api.vaultLock();
      if (!sessionIsCurrent(token)) return;
      purgeSessionState();
      unlocked = false;
      lastActivity = Date.now();
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
    } finally {
      locking = false;
    }
  }

  async function lockWithGuard() {
    if (!unlocked || locking) return;
    const token = sessionId;
    if (
      editor &&
      !confirm(
        "Le brouillon de l’éditeur n’est pas enregistré.\nL’abandonner et verrouiller le coffre ?",
      )
    ) {
      return;
    }
    if (status?.dirty) {
      if (
        confirm(
          "Le coffre contient des modifications non enregistrées.\nLes enregistrer avant de verrouiller ?",
        )
      ) {
        if (!(await saveVault())) return;
      } else if (
        !confirm("Abandonner les modifications non enregistrées et verrouiller ?")
      ) {
        return;
      }
    }
    if (!sessionIsCurrent(token)) return;
    await lockNow();
  }

  async function autoLock() {
    if (!unlocked || locking) return;
    const token = sessionId;
    if (status?.dirty) {
      if (!(await saveVault())) return;
    }
    if (!sessionIsCurrent(token)) return;
    // Pas de dialogue pendant l’auto-verrouillage : les brouillons sont purgés.
    await lockNow();
  }

  function onSettingsUpdated(next: Settings) {
    settings = next;
    setClipboardClearSeconds(next.clipboard_clear_seconds);
    lastActivity = Date.now();
  }

  async function onVaultChanged() {
    const token = sessionId;
    await refresh();
    if (!sessionIsCurrent(token)) return;
    if (selected) await loadDetails(selected);
  }

  function openNew(group?: string) {
    editor = { mode: "new", group: group ?? selectedGroup ?? "" };
    paletteOpen = false;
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
    const token = sessionId;
    if (editor?.mode === "new") {
      const uuid = await api.entryAdd(group, draft);
      if (!sessionIsCurrent(token)) return;
      editor = null;
      await refresh();
      if (!sessionIsCurrent(token)) return;
      await selectEntry(uuid);
    } else if (editor?.mode === "edit") {
      const uuid = editor.uuid;
      const previousGroup = editor.group;
      await api.entryUpdate(uuid, draft);
      if (!sessionIsCurrent(token)) return;
      if (group !== previousGroup) {
        await api.entryMove(uuid, group);
        if (!sessionIsCurrent(token)) return;
      }
      editor = null;
      await refresh();
      if (!sessionIsCurrent(token)) return;
      await selectEntry(uuid);
    }
  }

  async function toggleFavorite() {
    if (!details) return;
    const current = details;
    const token = sessionId;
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
      if (!sessionIsCurrent(token)) return;
      await refresh();
      if (!sessionIsCurrent(token)) return;
      await loadDetails(current.info.uuid);
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
    }
  }

  async function duplicateEntry() {
    if (!details) return;
    const current = details;
    const token = sessionId;
    try {
      const uuid = await api.entryAdd(current.info.group, {
        title: `${current.info.title} (copie)`,
        username: current.info.username,
        password: current.password,
        url: current.info.url,
        notes: current.notes,
        tags: current.info.tags,
        custom_fields: current.custom_fields,
        otp: current.otp,
        favorite: current.info.favorite,
      });
      if (!sessionIsCurrent(token)) return;
      await refresh();
      if (!sessionIsCurrent(token)) return;
      await selectEntry(uuid);
      if (!sessionIsCurrent(token)) return;
      showToast("Entrée dupliquée", { icon: "content_copy" });
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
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
    const token = sessionId;
    const uuid = details.info.uuid;
    try {
      const restored = await api.entryRestoreHistory(uuid, index);
      if (!sessionIsCurrent(token) || selected !== uuid) return;
      details = restored;
      await refresh();
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
    }
  }

  async function addAttachment() {
    if (!details) return;
    const token = sessionId;
    const uuid = details.info.uuid;
    const source = await openDialog({
      title: "Choisir une pièce jointe",
      multiple: false,
    });
    if (typeof source !== "string") return;
    if (!sessionIsCurrent(token) || selected !== uuid) return;
    const name = source.split(/[\\/]/).pop() || "piece-jointe";
    try {
      const updated = await api.entryAttachmentAdd(uuid, name, source);
      if (!sessionIsCurrent(token) || selected !== uuid) return;
      details = updated;
      await refresh();
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
    }
  }

  async function exportAttachment(name: string) {
    if (!details) return;
    const token = sessionId;
    const uuid = details.info.uuid;
    const target = await saveDialog({
      title: "Exporter la pièce jointe",
      defaultPath: name,
    });
    if (typeof target !== "string") return;
    if (!sessionIsCurrent(token) || selected !== uuid) return;
    try {
      await api.entryAttachmentExport(uuid, name, target);
      if (!sessionIsCurrent(token)) return;
      showToast("Pièce jointe exportée", { icon: "download" });
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
    }
  }

  async function removeAttachment(name: string) {
    if (!details) return;
    const token = sessionId;
    const uuid = details.info.uuid;
    if (!confirm(`Supprimer la pièce jointe « ${name} » ?`)) return;
    if (!sessionIsCurrent(token) || selected !== uuid) return;
    try {
      const updated = await api.entryAttachmentRemove(uuid, name);
      if (!sessionIsCurrent(token) || selected !== uuid) return;
      details = updated;
      await refresh();
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
    }
  }

  async function onDelete() {
    if (!details) return;
    const current = details;
    if (!confirm(`Supprimer « ${current.info.title} » ?`)) return;
    const token = sessionId;
    try {
      await api.entryDelete(current.info.uuid);
      if (!sessionIsCurrent(token)) return;
      selected = null;
      details = null;
      detailOpen = false;
      await refresh();
      if (!sessionIsCurrent(token)) return;
      showToast("Entrée supprimée", { icon: "delete" });
    } catch (e) {
      if (sessionIsCurrent(token)) setError(e);
    }
  }

  function openGeneratorForSelected() {
    if (!details) return;
    generatorTarget = details.info.uuid;
    setView("generator");
  }

  async function onGeneratorApplied(uuid: string) {
    const token = sessionId;
    await refresh();
    if (!sessionIsCurrent(token)) return;
    if (selected === uuid) await loadDetails(uuid);
  }

  function onFilterChip(next: Filter) {
    void setFilter(next);
  }

  function emptyActionIcon(action: string): string {
    switch (action) {
      case "add":
        return "add";
      case "clear-search":
        return "close";
      case "retry-search":
      case "retry-audit":
        return "refresh";
      default:
        return "grid_view";
    }
  }

  async function onEmptyAction() {
    switch (emptyState.action) {
      case "add":
        openNew();
        break;
      case "clear-search":
        clearSearch();
        break;
      case "retry-search":
        await runSearch();
        break;
      case "retry-audit":
        await loadAudit();
        break;
      case "show-all":
        await setFilter("all");
        break;
    }
  }

  async function paletteAction(id: string) {
    paletteOpen = false;
    if (id === "new") openNew();
    else if (id === "all" || id === "favorites" || id === "review" || id === "recent") {
      await setFilter(id);
    } else if (id === "generator" || id === "settings") {
      setView(id);
    } else if (id === "theme") {
      toggleTheme();
    } else if (id === "backup") {
      await createBackupQuick();
    } else if (id === "lock") {
      await lockWithGuard();
    }
  }

  async function paletteSelectEntry(uuid: string) {
    paletteOpen = false;
    view = "vault";
    filter = "all";
    selectedGroup = null;
    if (query) clearSearch();
    await selectEntry(uuid);
  }

  function onKeydown(event: KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
      event.preventDefault();
      void saveVault();
    }
    if (
      (event.ctrlKey || event.metaKey) &&
      event.key.toLowerCase() === "k" &&
      unlocked &&
      !editor
    ) {
      event.preventDefault();
      paletteOpen = !paletteOpen;
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if !unlocked}
  <LockScreen
    onUnlocked={async () => {
      sessionId += 1;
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
            >{vaultName || "Coffre personnel"}</span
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
            onclick={() => onFilterChip("all")}
            ondragover={(e) => onGroupDragOver(e, "")}
            ondragleave={() => onGroupDragLeave("")}
            ondrop={(e) => onGroupDrop(e, "")}
          >
            <Icon name="grid_view" class="icon--sm" />
            <span class="nav-item__label">Toutes les entrées</span>
            <span class="nav-count">{entries.length}</span>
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
            onclick={() => onFilterChip("favorites")}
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
            onclick={() => onFilterChip("review")}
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
            onclick={() => onFilterChip("recent")}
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
                  onkeydown={(e) => {
                    if (e.key === "Enter") commitRenameGroup();
                    if (e.key === "Escape") renamingPath = null;
                  }}
                  onblur={commitRenameGroup}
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
                ondragover={(e) => onGroupDragOver(e, group.path)}
                ondragleave={() => onGroupDragLeave(group.path)}
                ondrop={(e) => onGroupDrop(e, group.path)}
              >
                <button
                  class="nav-item dir-main"
                  type="button"
                  onclick={() => selectGroup(group.path)}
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
                    onclick={() => startRenameGroup(group)}
                  >
                    <Icon name="edit" class="icon--sm" />
                  </button>
                  <button
                    class="icon-btn danger"
                    type="button"
                    title="Supprimer le dossier"
                    aria-label={`Supprimer ${group.name}`}
                    onclick={() => deleteGroup(group)}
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
                onkeydown={(e) => {
                  if (e.key === "Enter") commitCreateGroup();
                  if (e.key === "Escape") creatingGroup = false;
                }}
                onblur={commitCreateGroup}
              />
            </div>
          {:else}
            <button class="nav-item new-dir" type="button" onclick={startCreateGroup}>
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
            onclick={() => setView("generator")}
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
            onclick={() => setView("settings")}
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
            onclick={lockWithGuard}
          >
            <Icon name="lock" class="icon--sm" /><span>Verrouiller</span>
          </button>
          <ThemeToggle />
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
            <p class="topbar__eyebrow">{eyebrow}</p>
            <h1 class="topbar__heading" title={listTitle}>{listTitle}</h1>
          </div>
        </div>
        <div class="topbar__actions">
          <button
            class="command-btn"
            type="button"
            aria-haspopup="dialog"
            onclick={() => (paletteOpen = true)}
          >
            <Icon name="search" class="icon--sm" />
            <span class="command-btn__label">Rechercher une entrée…</span>
            <kbd>Ctrl K</kbd>
          </button>
          <button
            class="btn btn--primary topbar__add"
            type="button"
            aria-label="Nouvelle entrée"
            title="Nouvelle entrée"
            onclick={() => openNew()}
          >
            <Icon name="add" class="icon--sm" />
            <span class="topbar__add-label">Nouvelle entrée</span>
          </button>
          <ThemeToggle class="topbar__theme" />
          <button
            class="icon-btn topbar__backup"
            type="button"
            aria-label="Créer une sauvegarde .bak"
            title="Créer une sauvegarde .bak"
            onclick={createBackupQuick}
          >
            <Icon name="backup" class="icon--sm" />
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
          <span class="avatar" title={status?.path ?? vaultName} aria-hidden="true"
            >{vaultInitials}</span
          >
        </div>
      </header>

      {#if error}
        <div class="form-summary page-error" role="alert">
          <strong>{error}</strong>
          <button
            class="icon-btn"
            type="button"
            aria-label="Fermer le message"
            title="Fermer"
            onclick={() => (error = "")}
          >
            <Icon name="close" class="icon--sm" />
          </button>
        </div>
      {/if}

      <main class="main" id="main" tabindex="-1">
        {#if view === "vault"}
          <section class="view" aria-label="Coffre">
            <div class="vault-layout">
              <section class="list-pane" aria-label="Liste des entrées">
                <div class="list-toolbar">
                  <label class="sr-only" for="search-input"
                    >Rechercher dans le coffre</label
                  >
                  <div class="search-field">
                    <Icon name="search" class="icon--sm" />
                    <input
                      id="search-input"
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
                        <Icon name="close" class="icon--sm" />
                      </button>
                    {/if}
                  </div>
                  <div class="list-meta">
                    <p class="list-count" role="status" aria-live="polite">
                      {listSummary}
                    </p>
                  </div>
                  <div
                    class="filter-chips"
                    role="group"
                    aria-label="Filtrer le coffre"
                  >
                    {#each FILTERS as chip (chip)}
                      <button
                        class="filter-chip"
                        class:is-active={filter === chip &&
                          selectedGroup === null &&
                          view === "vault"}
                        type="button"
                        aria-pressed={filter === chip &&
                          selectedGroup === null &&
                          view === "vault"}
                        onclick={() => onFilterChip(chip)}
                      >
                        {chip === "all"
                          ? "Toutes"
                          : chip === "favorites"
                            ? "Favoris"
                            : chip === "review"
                              ? "À vérifier"
                              : "Récents"}
                      </button>
                    {/each}
                  </div>
                  <div class="narrow-group-bar">
                    <div class="select-wrap">
                      <label class="sr-only" for="narrow-group">Dossier</label>
                      <select
                        id="narrow-group"
                        class="select"
                        value={selectedGroup ?? ""}
                        onchange={(e) =>
                          selectGroup(
                            (e.target as HTMLSelectElement).value || null,
                          )}
                      >
                        <option value="">Tous les dossiers</option>
                        {#each groups as group (group.path)}
                          <option value={group.path}>
                            {"— ".repeat(group.depth)}{group.name} ({group.total_entries})
                          </option>
                        {/each}
                      </select>
                      <Icon name="expand_more" class="icon--sm select-wrap__icon" />
                    </div>
                    <button
                      class="icon-btn icon-btn--tonal"
                      type="button"
                      title="Nouveau dossier"
                      aria-label="Nouveau dossier"
                      onclick={startCreateGroup}
                    >
                      <Icon name="add" class="icon--sm" />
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
                        onclick={() => deleteGroup(selectedGroupInfo)}
                      >
                        <Icon name="delete" class="icon--sm" />
                      </button>
                    {/if}
                  </div>
                </div>

                {#if filteredEntries.length > 0}
                  <EntryList
                    entries={filteredEntries}
                    {selected}
                    onselect={selectEntry}
                    {reviewIds}
                  />
                {:else}
                  <div class="empty-state">
                    <span class="empty-state__icon" aria-hidden="true">
                      <Icon name={emptyState.icon} class="icon--lg" />
                    </span>
                    <h3>{emptyState.title}</h3>
                    <p>{emptyState.text}</p>
                    <button
                      class="btn btn--tonal"
                      type="button"
                      onclick={onEmptyAction}
                    >
                      <Icon
                        name={emptyActionIcon(emptyState.action)}
                        class="icon--sm"
                      />{emptyState.label}
                    </button>
                  </div>
                {/if}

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
                class:is-open={narrow && detailOpen}
                aria-hidden="true"
                onclick={backToList}
              ></div>

              <aside
                class="detail-pane"
                class:is-open={narrow && detailOpen}
                aria-label="Détail de l’entrée"
              >
                {#if details}
                  <EntryDetail
                    {details}
                    review={currentReview}
                    onedit={openEdit}
                    ondelete={onDelete}
                    onback={backToList}
                    onfavorite={toggleFavorite}
                    onduplicate={duplicateEntry}
                    ongenerate={openGeneratorForSelected}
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
                          onclick={() => openNew()}
                        >
                          <Icon name="add" class="icon--sm" />Nouvelle entrée
                        </button>
                      </div>
                    </div>
                  </div>
                {/if}
              </aside>
            </div>
          </section>
        {:else if view === "generator"}
          <GeneratorView
            {entries}
            onnotify={showToast}
            onapplied={onGeneratorApplied}
            initialTarget={generatorTarget}
          />
        {:else}
          <SettingsView
            {settings}
            vaultStatus={status}
            {auditState}
            onsettingsupdated={onSettingsUpdated}
            onvaultchanged={onVaultChanged}
            onlocknow={() => void lockWithGuard()}
            onauditretry={() => void loadAudit()}
            onviewreview={() => void setFilter("review")}
          />
        {/if}
      </main>
    </div>

    <nav class="bottom-nav" aria-label="Navigation mobile">
      <button
        class="bottom-nav__item"
        class:is-active={view === "vault" && filter !== "favorites"}
        type="button"
        onclick={() => onFilterChip("all")}
      >
        <Icon name="grid_view" /><span>Coffre</span>
      </button>
      <button
        class="bottom-nav__item"
        class:is-active={view === "vault" && filter === "favorites"}
        type="button"
        onclick={() => onFilterChip("favorites")}
      >
        <Icon name="star" /><span>Favoris</span>
      </button>
      <button
        class="bottom-nav__item"
        class:is-active={view === "generator"}
        type="button"
        onclick={() => setView("generator")}
      >
        <Icon name="key" /><span>Générateur</span>
      </button>
      <button
        class="bottom-nav__item"
        class:is-active={view === "settings"}
        type="button"
        onclick={() => setView("settings")}
      >
        <Icon name="settings" /><span>Réglages</span>
      </button>
    </nav>
  </div>

  {#if editor}
    <EntryEditor
      title={editor.mode === "new" ? "Nouvelle entrée" : "Modifier l’entrée"}
      initialGroup={editor.group}
      initial={editor.mode === "new" ? { title: "" } : editor.initial}
      onSave={onEditorSave}
      onClose={() => (editor = null)}
    />
  {/if}

  {#if paletteOpen}
    <CommandPalette
      {entries}
      onselectentry={paletteSelectEntry}
      onaction={paletteAction}
      onclose={() => (paletteOpen = false)}
    />
  {/if}

  {#if toast}
    <div class="toast" class:toast--error={toast.error} role="status">
      <Icon name={toast.icon ?? "check_circle"} class="icon--sm" />
      <span class="toast__message">{toast.message}</span>
      <button class="toast__action" type="button" onclick={() => (toast = null)}>
        Fermer
      </button>
    </div>
  {/if}
{/if}

<style>
  .page-error {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin: 10px 24px 0;
  }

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

  .narrow-group-bar {
    display: none;
    align-items: center;
    gap: 6px;
  }

  .narrow-group-bar .select-wrap {
    flex: 1;
    min-width: 0;
  }

  .narrow-group-bar .select {
    width: 100%;
    min-width: 0;
  }

  @media (max-width: 1080px) {
    .narrow-group-bar {
      display: flex;
    }
  }

  @media (max-width: 767px) {
    .page-error {
      margin: 8px 12px 0;
    }
  }
</style>
