import type { EntryDraft, EntryInfo } from "#lib/types.ts";

/** Vues principales de la route, partagées avec ses composants présentiels. */
export type View = "vault" | "generator" | "settings";

export type Filter = "all" | "favorites" | "review" | "recent";

/** Résultat de recherche distinct du coffre canonique `entries`. */
export type SearchState =
  | { status: "idle" }
  | { status: "loading"; query: string }
  | { status: "ready"; query: string; results: EntryInfo[] }
  | { status: "error"; query: string; message: string };

export type ToastMessage = {
  message: string;
  icon?: string;
  error?: boolean;
};

export type EditorState =
  | null
  | { mode: "new"; group: string }
  | { mode: "edit"; uuid: string; initial: EntryDraft; group: string };

export interface ReviewMessage {
  title: string;
  text: string;
}

export type EmptyAction =
  | "add"
  | "clear-search"
  | "retry-search"
  | "retry-audit"
  | "show-all";

export interface EmptyState {
  icon: string;
  title: string;
  text: string;
  label: string;
  action: EmptyAction;
}
