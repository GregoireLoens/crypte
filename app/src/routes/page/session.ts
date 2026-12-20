/** Garde partagée par les lectures asynchrones de la route. */
export function sessionIsCurrent(
  pageActive: boolean,
  sessionId: number,
  token: number,
): boolean {
  return pageActive && token === sessionId;
}

/**
 * Compteurs de requêtes volontairement non réactifs : ils invalident des
 * réponses, mais ne doivent pas déclencher eux-mêmes un effet Svelte.
 */
export class RequestCounters {
  refreshRequest = 0;
  searchRequest = 0;
  auditRequest = 0;
  detailsRequest = 0;

  nextRefresh(): number {
    return ++this.refreshRequest;
  }

  nextSearch(): number {
    return ++this.searchRequest;
  }

  nextAudit(): number {
    return ++this.auditRequest;
  }

  nextDetails(): number {
    return ++this.detailsRequest;
  }

  /** Ordre historique conservé pour le lock et le démontage. */
  invalidate(): void {
    this.refreshRequest += 1;
    this.searchRequest += 1;
    this.auditRequest += 1;
    this.detailsRequest += 1;
  }
}
