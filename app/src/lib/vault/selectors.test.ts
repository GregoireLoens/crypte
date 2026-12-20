import { describe, expect, it } from "vitest";
import type {
  AuditEntry,
  AuditReport,
  AuditState,
  EntryInfo,
} from "#lib/types.ts";
import {
  RECENT_WINDOW_SECONDS,
  countFavorites,
  countReview,
  emptyActionIcon,
  emptyState,
  filteredEntries,
  listSummary,
  reviewIds,
  reviewMap,
  searchFailed,
  searchReady,
  searchResults,
} from "#lib/vault/selectors.ts";
import type { SearchState } from "#lib/vault/types.ts";

function makeEntry(overrides: Partial<EntryInfo> = {}): EntryInfo {
  return {
    uuid: "entry-1",
    title: "Entry 1",
    username: "alice",
    url: null,
    group: "",
    tags: [],
    favorite: false,
    has_totp: false,
    ...overrides,
  };
}

function makeAuditEntry(uuid: string, title = uuid): AuditEntry {
  return {
    uuid,
    title,
    username: null,
    group: "",
    score: 1,
    length: 8,
  };
}

function makeReport(overrides: Partial<AuditReport> = {}): AuditReport {
  return {
    total_entries: 0,
    weak: [],
    reused: [],
    old: [],
    without_totp: 0,
    ...overrides,
  };
}

describe("sélecteurs du coffre", () => {
  it("construit la revue avec la priorité réutilisé puis ancien", () => {
    const sharedA = makeAuditEntry("a", "Alpha");
    const sharedB = makeAuditEntry("b", "Beta");
    const old = makeAuditEntry("old", "Ancien");
    const map = reviewMap(
      makeReport({
        weak: [sharedA],
        reused: [{ count: 2, entries: [sharedA, sharedB] }],
        old: [sharedA, old],
      }),
    );

    expect(map.get("a")?.title).toBe("Mot de passe réutilisé");
    expect(map.get("a")?.text).toContain("« Beta »");
    expect(map.get("b")?.title).toBe("Mot de passe réutilisé");
    expect(map.get("old")?.title).toBe("Mot de passe ancien");
    expect(reviewIds(map)).toEqual(new Set(["a", "b", "old"]));
    expect(reviewMap(null).size).toBe(0);
  });

  it("compte les favoris et les entrées à vérifier sur le coffre canonique", () => {
    const entries = [
      makeEntry({ uuid: "a", favorite: true }),
      makeEntry({ uuid: "b" }),
      makeEntry({ uuid: "c", favorite: true }),
    ];
    expect(countFavorites(entries)).toBe(2);
    expect(countReview(entries, new Set(["b", "c", "absent"]))).toBe(2);
  });

  it("ignore les résultats et erreurs de recherche obsolètes", () => {
    const results = [makeEntry()];
    const ready: SearchState = {
      status: "ready",
      query: "git",
      results,
    };
    expect(searchResults(ready, " git ")).toBe(results);
    expect(searchReady(ready, "git")).toBe(true);
    expect(searchResults(ready, "autre")).toBeNull();
    expect(searchReady(ready, "autre")).toBe(false);

    const error: SearchState = {
      status: "error",
      query: "git",
      message: "indisponible",
    };
    expect(searchFailed(error, " git ")).toBe(true);
    expect(searchFailed(error, "autre")).toBe(false);
    expect(searchFailed({ status: "idle" }, "git")).toBe(false);
  });

  it("filtre les résultats sans remplacer la liste canonique", () => {
    const entries = [
      makeEntry({ uuid: "a", group: "Parent", favorite: false }),
      makeEntry({
        uuid: "b",
        title: "Beta",
        group: "Parent/Child",
        favorite: true,
      }),
      makeEntry({ uuid: "c", group: "Other", favorite: true }),
    ];
    const results = [entries[1]];

    expect(
      filteredEntries({
        entries,
        searchResults: null,
        query: "",
        selectedGroup: null,
        filter: "all",
        reviewIds: new Set(),
      }),
    ).toBe(entries);
    expect(
      filteredEntries({
        entries,
        searchResults: results,
        query: " Beta ",
        selectedGroup: "Parent",
        filter: "favorites",
        reviewIds: new Set(),
      }),
    ).toEqual([entries[1]]);
    expect(entries).toHaveLength(3);
    expect(
      filteredEntries({
        entries,
        searchResults: null,
        query: "",
        selectedGroup: null,
        filter: "review",
        reviewIds: new Set(["c"]),
      }),
    ).toEqual([entries[2]]);
  });

  it("tri les récents sans muter la source et respecte la fenêtre de 14 jours", () => {
    const nowMs = 1_700_000_000_000;
    const nowSeconds = nowMs / 1000;
    const entries = [
      makeEntry({ uuid: "old", last_modified: nowSeconds - RECENT_WINDOW_SECONDS - 1 }),
      makeEntry({ uuid: "older", last_modified: nowSeconds - 20 }),
      makeEntry({ uuid: "newer", last_modified: nowSeconds - 10 }),
    ];
    const result = filteredEntries({
      entries,
      searchResults: null,
      query: "",
      selectedGroup: null,
      filter: "recent",
      reviewIds: new Set(),
      nowMs,
    });
    expect(result.map((entry) => entry.uuid)).toEqual(["newer", "older"]);
    expect(entries.map((entry) => entry.uuid)).toEqual(["old", "older", "newer"]);
  });

  it("formate les résumés de liste et les actions vides", () => {
    expect(
      listSummary({
        count: 2,
        query: " git ",
        searchFailed: false,
        searchReady: true,
        filter: "all",
        selectedGroup: null,
      }),
    ).toBe("2 résultats pour « git »");
    expect(
      listSummary({
        count: 0,
        query: "git",
        searchFailed: true,
        searchReady: false,
        filter: "all",
        selectedGroup: null,
      }),
    ).toBe("Recherche indisponible");
    expect(
      listSummary({
        count: 1,
        query: "",
        searchFailed: false,
        searchReady: false,
        filter: "favorites",
        selectedGroup: null,
      }),
    ).toBe("1 favori");
    expect(
      listSummary({
        count: 0,
        query: "",
        searchFailed: false,
        searchReady: false,
        filter: "recent",
        selectedGroup: null,
      }),
    ).toBe("0 entrée récente");
    expect(emptyActionIcon("retry-search")).toBe("refresh");
    expect(emptyActionIcon("clear-search")).toBe("close");
    expect(emptyActionIcon("show-all")).toBe("grid_view");
  });

  it("décrit les états vides de recherche, de coffre et d’audit", () => {
    const base = {
      entries: [makeEntry()],
      query: "",
      searchState: { status: "idle" } as SearchState,
      searchFailed: false,
      searchReady: false,
      filter: "all" as const,
      selectedGroup: null,
      auditState: { status: "idle" } as AuditState,
    };
    expect(emptyState({ ...base, entries: [] })).toMatchObject({
      title: "Votre coffre est vide",
      action: "add",
    });
    expect(
      emptyState({
        ...base,
        query: "git",
        searchState: { status: "error", query: "git", message: "panne" },
        searchFailed: true,
      }),
    ).toMatchObject({ title: "Recherche indisponible", text: "panne" });
    expect(
      emptyState({
        ...base,
        query: "git",
        searchState: { status: "loading", query: "git" },
      }),
    ).toMatchObject({ title: "Recherche en cours…", action: "clear-search" });
    expect(
      emptyState({ ...base, filter: "review", auditState: { status: "loading" } }),
    ).toMatchObject({ title: "Analyse en cours…", action: "show-all" });
    expect(
      emptyState({
        ...base,
        filter: "review",
        auditState: { status: "error", message: "panne audit" },
      }),
    ).toMatchObject({ title: "Analyse impossible", text: "panne audit" });
    expect(
      emptyState({
        ...base,
        filter: "review",
        auditState: { status: "ready", report: makeReport() },
      }),
    ).toMatchObject({ title: "Tout est en ordre" });
    expect(emptyState({ ...base, selectedGroup: "Dossier" })).toMatchObject({
      title: "Dossier vide",
      action: "show-all",
    });
  });
});
