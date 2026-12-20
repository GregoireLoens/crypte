import type { CommandError, CommandErrorCode } from "./types";

export const COMMAND_ERROR_CODES = [
  "locked",
  "invalid_input",
  "invalid_uuid",
  "not_found",
  "already_exists",
  "wrong_key",
  "no_backup",
  "io",
  "internal",
] as const satisfies readonly CommandErrorCode[];

/** Erreur normalisée à la frontière Tauri / frontend. */
export class ApiError extends Error implements CommandError {
  readonly code: CommandErrorCode;

  constructor(code: CommandErrorCode, message: string) {
    super(message);
    this.name = "ApiError";
    this.code = code;
  }
}

/**
 * Convertit les erreurs Tauri, les Error JavaScript et les anciennes erreurs
 * texte en une forme unique. Un code inconnu est dégradé en `internal`, mais
 * son message reste lisible pour préparer une évolution du contrat.
 */
export function asApiError(error: unknown): ApiError {
  if (error instanceof ApiError) return error;

  if (typeof error === "object" && error !== null) {
    const candidate = error as Partial<CommandError>;
    if (typeof candidate.message === "string") {
      const code =
        typeof candidate.code === "string" &&
        (COMMAND_ERROR_CODES as readonly string[]).includes(candidate.code)
          ? (candidate.code as CommandErrorCode)
          : "internal";
      return new ApiError(code, candidate.message);
    }
  }

  if (error instanceof Error) {
    return new ApiError("internal", error.message);
  }
  return new ApiError("internal", String(error));
}

export function errorMessage(error: unknown): string {
  return asApiError(error).message;
}
