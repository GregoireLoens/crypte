import type {
  AuditReport,
  AuditState,
  EntryInfo,
} from "#lib/types.ts";
import type {
  EmptyState,
  Filter,
  ReviewMessage,
  SearchState,
} from "#lib/vault/types.ts";

export const FILTERS: Filter[] = ["all", "favorites", "review", "recent"];
export const FILTER_TITLES: Record<Filter, string> = {
  all: "Toutes les entrées",
  favorites: "Favoris",
  review: "À vérifier",
  recent: "Récents",
};
export const RECENT_WINDOW_SECONDS = 14 * 24 * 60 * 60;

/** Construit les messages de revue sans toucher à l’état de la route. */
export function reviewMap(
  report: AuditReport | null,
): Map<string, ReviewMessage> {
  const map = new Map<string, ReviewMessage>();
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
}

export function reviewIds(
  map: ReadonlyMap<string, ReviewMessage>,
): Set<string> {
  return new Set(map.keys());
}

export function countFavorites(entries: EntryInfo[]): number {
  return entries.filter((entry) => entry.favorite).length;
}

export function countReview(
  entries: EntryInfo[],
  ids: ReadonlySet<string>,
): number {
  return entries.filter((entry) => ids.has(entry.uuid)).length;
}

/** Les résultats ne sont exposés que s’ils correspondent à la requête courante. */
export function searchResults(
  state: SearchState,
  query: string,
): EntryInfo[] | null {
  const normalizedQuery = query.trim();
  return state.status === "ready" && state.query === normalizedQuery
    ? state.results
    : null;
}

export function searchReady(state: SearchState, query: string): boolean {
  return query.trim().length > 0 && searchResults(state, query) !== null;
}

export function searchFailed(state: SearchState, query: string): boolean {
  const normalizedQuery = query.trim();
  return (
    normalizedQuery.length > 0 &&
    state.status === "error" &&
    state.query === normalizedQuery
  );
}

export interface FilteredEntriesOptions {
  entries: EntryInfo[];
  searchResults: EntryInfo[] | null;
  query: string;
  selectedGroup: string | null;
  filter: Filter;
  reviewIds: ReadonlySet<string>;
  /** Horloge en millisecondes, injectable pour les tests. */
  nowMs?: number;
}

/** Filtre une liste dérivée ; `entries` reste la source canonique du coffre. */
export function filteredEntries({
  entries,
  searchResults: results,
  query,
  selectedGroup,
  filter,
  reviewIds: ids,
  nowMs,
}: FilteredEntriesOptions): EntryInfo[] {
  let list = query.trim() ? (results ?? []) : entries;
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
    list = list.filter((entry) => ids.has(entry.uuid));
  } else if (filter === "recent") {
    const threshold = (nowMs ?? Date.now()) / 1000 - RECENT_WINDOW_SECONDS;
    list = list
      .filter((entry) => (entry.last_modified ?? 0) >= threshold)
      .slice()
      .sort((a, b) => (b.last_modified ?? 0) - (a.last_modified ?? 0));
  }
  return list;
}

export interface ListSummaryOptions {
  count: number;
  query: string;
  searchFailed: boolean;
  searchReady: boolean;
  filter: Filter;
  selectedGroup: string | null;
}

export function listSummary({
  count,
  query,
  searchFailed: failed,
  searchReady: ready,
  filter,
  selectedGroup,
}: ListSummaryOptions): string {
  const plural = count > 1 ? "entrées" : "entrée";
  if (query.trim()) {
    if (failed) return "Recherche indisponible";
    if (!ready) return "Recherche en cours…";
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
}

export interface EmptyStateOptions {
  entries: EntryInfo[];
  query: string;
  searchState: SearchState;
  searchFailed: boolean;
  searchReady: boolean;
  filter: Filter;
  selectedGroup: string | null;
  auditState: AuditState;
}

/** Décrit l’état vide sans connaître les actions ni les API de la route. */
export function emptyState({
  entries,
  query,
  searchState,
  searchFailed: failed,
  searchReady: ready,
  filter,
  selectedGroup,
  auditState,
}: EmptyStateOptions): EmptyState {
  if (query.trim()) {
    if (failed) {
      return {
        icon: "error",
        title: "Recherche indisponible",
        text: searchState.status === "error" ? searchState.message : "",
        label: "Réessayer",
        action: "retry-search",
      };
    }
    if (!ready) {
      return {
        icon: "search",
        title: "Recherche en cours…",
        text: `Recherche de « ${query.trim()} » dans le coffre.`,
        label: "Annuler",
        action: "clear-search",
      };
    }
    return {
      icon: "search_off",
      title: "Aucun résultat",
      text: `Rien ne correspond à « ${query.trim()} » dans cette vue. Essayez un autre nom, domaine ou identifiant.`,
      label: "Effacer la recherche",
      action: "clear-search",
    };
  }
  if (entries.length === 0) {
    return {
      icon: "lock",
      title: "Votre coffre est vide",
      text: "Ajoutez votre première entrée pour commencer.",
      label: "Ajouter une entrée",
      action: "add",
    };
  }
  if (filter === "favorites" && selectedGroup === null) {
    return {
      icon: "star",
      title: "Aucun favori",
      text: "Ajoutez une étoile à une entrée pour la retrouver ici en un clin d’œil.",
      label: "Voir toutes les entrées",
      action: "show-all",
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
          action: "retry-audit",
        };
      case "loading":
        return {
          icon: "shield",
          title: "Analyse en cours…",
          text: "Les mots de passe sont analysés localement.",
          label: "Voir toutes les entrées",
          action: "show-all",
        };
      case "error":
        return {
          icon: "error",
          title: "Analyse impossible",
          text: auditState.message,
          label: "Réessayer",
          action: "retry-audit",
        };
      case "ready":
        return {
          icon: "verified_user",
          title: "Tout est en ordre",
          text: "Aucun mot de passe faible ou réutilisé dans ce coffre.",
          label: "Voir toutes les entrées",
          action: "show-all",
        };
    }
  }
  if (filter === "recent" && selectedGroup === null) {
    return {
      icon: "history",
      title: "Aucune entrée récente",
      text: "Les entrées modifiées au cours des 14 derniers jours apparaîtront ici.",
      label: "Voir toutes les entrées",
      action: "show-all",
    };
  }
  if (selectedGroup !== null) {
    return {
      icon: "folder",
      title: "Dossier vide",
      text: "Aucune entrée ne correspond à ce dossier et à ce filtre.",
      label: "Voir toutes les entrées",
      action: "show-all",
    };
  }
  return {
    icon: "search_off",
    title: "Aucune entrée",
    text: "Ajoutez une entrée ou modifiez votre recherche.",
    label: "Ajouter une entrée",
    action: "add",
  };
}

export function emptyActionIcon(action: string): string {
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
