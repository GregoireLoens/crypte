import { describe, expect, it } from "vitest";
import { RequestCounters, sessionIsCurrent } from "./session.ts";

describe("garde de session", () => {
  it("refuse les jetons obsolètes et les lectures après démontage", () => {
    expect(sessionIsCurrent(true, 4, 4)).toBe(true);
    expect(sessionIsCurrent(true, 4, 3)).toBe(false);
    expect(sessionIsCurrent(false, 4, 4)).toBe(false);
  });

  it("incrémente chaque compteur avant de retourner son jeton", () => {
    const counters = new RequestCounters();
    expect(counters.nextRefresh()).toBe(1);
    expect(counters.nextRefresh()).toBe(2);
    expect(counters.nextSearch()).toBe(1);
    expect(counters.nextAudit()).toBe(1);
    expect(counters.nextDetails()).toBe(1);
    expect(counters).toMatchObject({
      refreshRequest: 2,
      searchRequest: 1,
      auditRequest: 1,
      detailsRequest: 1,
    });
  });

  it("invalide les quatre familles dans l’ordre historique", () => {
    const counters = new RequestCounters();
    const order: string[] = [];
    for (const key of [
      "refreshRequest",
      "searchRequest",
      "auditRequest",
      "detailsRequest",
    ] as const) {
      let value = 0;
      Object.defineProperty(counters, key, {
        configurable: true,
        get: () => value,
        set: (next: number) => {
          order.push(key);
          value = next;
        },
      });
    }

    counters.invalidate();
    expect(order).toEqual([
      "refreshRequest",
      "searchRequest",
      "auditRequest",
      "detailsRequest",
    ]);
    expect(counters).toMatchObject({
      refreshRequest: 1,
      searchRequest: 1,
      auditRequest: 1,
      detailsRequest: 1,
    });
  });
});
