import type { AuditState } from "#lib/types.ts";

export function describeAudit(auditState: AuditState): string {
  switch (auditState.status) {
    case "ready":
      return `${auditState.report.weak.length} faible(s), ${auditState.report.reused.length} mot(s) de passe réutilisé(s), ${auditState.report.old.length} ancien(s).`;
    case "loading":
      return "Analyse locale du coffre en cours…";
    case "error":
      return `Analyse impossible : ${auditState.message}`;
    case "idle":
      return "Analyse locale du coffre pas encore lancée.";
  }
}

export function keyfileName(path: string): string {
  return path ? (path.split(/[\\/]/).pop() ?? path) : "";
}
