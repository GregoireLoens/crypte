// Service worker / page d'arrière-plan : orchestre l'extension et le pont natif.
// Aucun secret n'est journalisé ni écrit dans storage.local (seul le jeton
// d'appairage y est conservé). Les identifiants en attente d'enregistrement
// restent en mémoire vive du service worker.

if (typeof importScripts === "function") {
  importScripts("url.js");
}

(() => {
  const api: any = typeof browser !== "undefined" ? browser : chrome;
  const HOST_NAME = "dev.crypte.bridge";
  const STORAGE_TOKEN = "crypteToken";
  const STORAGE_PAIRING = "cryptePairing";

  interface PendingLogin {
    origin: string;
    username: string;
    password: string;
    title: string;
  }

  // Mot de passe en attente par onglet : jamais persisté sur disque.
  const pendingByTab = new Map<number, PendingLogin>();

  function ok(result: any): CrypteNativeResponse {
    return { ok: true, result };
  }

  function fail(code: string, message: string): CrypteNativeResponse {
    return { ok: false, error: { code, message } };
  }

  function actionApi(): any {
    return api.action || api.browserAction || null;
  }

  function updateBadge(): void {
    const action = actionApi();
    if (!action || typeof action.setBadgeText !== "function") return;
    try {
      const pending = action.setBadgeText({ text: pendingByTab.size > 0 ? "!" : "" });
      if (pending && typeof pending.catch === "function") pending.catch(() => {});
      if (typeof action.setBadgeBackgroundColor === "function") {
        const color = action.setBadgeBackgroundColor({ color: "#0b57d0" });
        if (color && typeof color.catch === "function") color.catch(() => {});
      }
    } catch {
      // API badge indisponible (certains navigateurs/tests).
    }
  }

  async function storageGet(keys: string[]): Promise<any> {
    try {
      return (await api.storage.local.get(keys)) || {};
    } catch {
      return {};
    }
  }

  async function storageSet(values: any): Promise<void> {
    try {
      await api.storage.local.set(values);
    } catch {
      // stockage indisponible : l'appairage échouera proprement plus tard.
    }
  }

  async function storageRemove(keys: string[]): Promise<void> {
    try {
      await api.storage.local.remove(keys);
    } catch {
      // ignorer
    }
  }

  // -- Pont natif -------------------------------------------------------------

  let port: any = null;
  let nextId = 1;
  const pendingCalls = new Map<
    number,
    { resolve: (value: CrypteNativeResponse) => void; timer: any }
  >();

  function ensurePort(): any {
    if (port) return port;
    port = api.runtime.connectNative(HOST_NAME);
    port.onMessage.addListener((message: any) => {
      const id = message && typeof message.id === "number" ? message.id : -1;
      const call = pendingCalls.get(id);
      if (!call) return;
      clearTimeout(call.timer);
      pendingCalls.delete(id);
      if (message.error) {
        call.resolve({
          ok: false,
          error: {
            code: String(message.error.code || "internal"),
            message: String(message.error.message || "erreur"),
          },
        });
      } else {
        call.resolve(ok(message.result));
      }
    });
    port.onDisconnect.addListener(() => {
      const lastError = api.runtime.lastError;
      const message =
        (lastError && lastError.message) ||
        "Hôte natif Crypte indisponible (application ou pont non installé).";
      port = null;
      for (const [, call] of pendingCalls) {
        clearTimeout(call.timer);
        call.resolve(fail("app_unavailable", message));
      }
      pendingCalls.clear();
    });
    return port;
  }

  function postNative(message: any, timeoutMs = 150000): Promise<CrypteNativeResponse> {
    return new Promise((resolve) => {
      let activePort: any;
      try {
        activePort = ensurePort();
      } catch (e: any) {
        resolve(fail("app_unavailable", String(e?.message || e)));
        return;
      }
      const id = nextId++;
      const timer = setTimeout(() => {
        pendingCalls.delete(id);
        resolve(fail("app_unavailable", "délai dépassé en attendant Crypte"));
      }, timeoutMs);
      pendingCalls.set(id, { resolve, timer });
      try {
        activePort.postMessage({ ...message, id });
      } catch (e: any) {
        clearTimeout(timer);
        pendingCalls.delete(id);
        try {
          activePort.disconnect();
        } catch {
          // ignorer
        }
        port = null;
        resolve(fail("app_unavailable", String(e?.message || e)));
      }
    });
  }

  async function nativeCall(
    method: string,
    params: any = null,
    auth = true,
  ): Promise<CrypteNativeResponse> {
    const message: any = { method, params };
    if (auth) {
      const stored = await storageGet([STORAGE_TOKEN]);
      const token = stored[STORAGE_TOKEN];
      if (typeof token !== "string" || !token) {
        return fail("not_paired", "Extension non connectée à Crypte.");
      }
      message.token = token;
    }
    message.extension_id = api.runtime && api.runtime.id ? api.runtime.id : "";
    return postNative(message);
  }

  function browserLabel(): string {
    const ua = (typeof navigator !== "undefined" && navigator.userAgent) || "";
    if (/Firefox\//i.test(ua)) return "Firefox";
    if (/Edg\//i.test(ua)) return "Edge";
    return "Chrome";
  }

  // -- Contexte (onglet + origine) -------------------------------------------

  async function getActiveTab(): Promise<any> {
    try {
      const tabs = await api.tabs.query({ active: true, currentWindow: true });
      return tabs && tabs.length > 0 ? tabs[0] : null;
    } catch {
      return null;
    }
  }

  async function resolveContext(
    sender: any,
  ): Promise<{ tabId: number | null; origin: string | null }> {
    let tabId: number | null =
      sender && sender.tab && typeof sender.tab.id === "number" ? sender.tab.id : null;
    let origin: string | null = null;
    const candidates: string[] = [];
    if (sender && typeof sender.url === "string") candidates.push(sender.url);
    if (sender && sender.tab && typeof sender.tab.url === "string") {
      candidates.push(sender.tab.url);
    }
    for (const candidate of candidates) {
      origin = crypteOriginFromUrl(candidate);
      if (origin) break;
    }
    if (!sender?.tab && !origin) {
      const tab = await getActiveTab();
      if (tab) {
        tabId = typeof tab.id === "number" ? tab.id : null;
        origin = crypteOriginFromUrl(tab.url || tab.pendingUrl || "");
        if (!origin && typeof tab.id === "number") {
          try {
            const reply = await api.tabs.sendMessage(tab.id, { type: "crypte:get-origin" });
            if (reply && typeof reply.origin === "string") {
              origin = crypteOriginFromUrl(reply.origin);
            }
          } catch {
            // pas de content script sur cette page
          }
        }
      }
    }
    if (origin) {
      const normalized = crypteNormalizeOrigin(origin);
      origin = normalized.ok && normalized.origin ? normalized.origin : null;
    }
    return { tabId, origin };
  }

  function pendingFor(tabId: number | null, origin: string | null): PendingLogin | undefined {
    if (tabId === null || !origin) return undefined;
    const pending = pendingByTab.get(tabId);
    if (!pending || pending.origin !== origin) return undefined;
    return pending;
  }

  function pendingPublic(pending: PendingLogin): any {
    return { origin: pending.origin, username: pending.username, title: pending.title };
  }

  async function buildState(sender: any): Promise<CrypteNativeResponse> {
    const ctx = await resolveContext(sender);
    const base: any = { origin: ctx.origin, tabId: ctx.tabId };
    const pending = pendingFor(ctx.tabId, ctx.origin);
    if (pending) base.pending = pendingPublic(pending);

    const stored = await storageGet([STORAGE_TOKEN]);
    if (!stored[STORAGE_TOKEN]) {
      return ok({ state: "unpaired", ...base });
    }

    const status = await nativeCall("status", null, true);
    if (!status.ok) {
      const error = status.error || { code: "internal", message: "erreur" };
      if (error.code === "not_paired") {
        await storageRemove([STORAGE_TOKEN, STORAGE_PAIRING]);
        return ok({ state: "unpaired", ...base });
      }
      if (error.code === "app_unavailable") {
        return ok({ state: "app_unavailable", error, ...base });
      }
      return ok({ state: "error", error, ...base });
    }
    if (status.result && status.result.locked) {
      return ok({ state: "locked", paired: true, ...base });
    }
    if (!ctx.origin) {
      return ok({ state: "unsupported", paired: true, ...base });
    }
    const matched = await nativeCall("entries/match", { origin: ctx.origin }, true);
    if (!matched.ok) {
      const error = matched.error || { code: "internal", message: "erreur" };
      if (error.code === "not_paired") {
        await storageRemove([STORAGE_TOKEN, STORAGE_PAIRING]);
        return ok({ state: "unpaired", ...base });
      }
      if (error.code === "locked") {
        return ok({ state: "locked", paired: true, ...base });
      }
      return ok({ state: "error", error, ...base });
    }
    const latestPending = pendingFor(ctx.tabId, ctx.origin);
    const result: any = {
      state: "ready",
      paired: true,
      origin: ctx.origin,
      tabId: ctx.tabId,
      entries: (matched.result && matched.result.entries) || [],
    };
    if (latestPending) result.pending = pendingPublic(latestPending);
    return ok(result);
  }

  async function sendToTab(tabId: number | null, message: any): Promise<any> {
    if (tabId === null) return { filled: false, error: "onglet introuvable" };
    try {
      return await api.tabs.sendMessage(tabId, message);
    } catch (e: any) {
      return { filled: false, error: String(e?.message || e) };
    }
  }

  function defaultPasswordOptions(): any {
    return {
      length: 20,
      lower: true,
      upper: true,
      digits: true,
      symbols: true,
      avoid_ambiguous: true,
    };
  }

  async function savePending(tabId: number | null): Promise<CrypteNativeResponse> {
    if (tabId === null) return fail("bad_request", "onglet introuvable");
    const pending = pendingByTab.get(tabId);
    if (!pending) return ok({ saved: false });

    const matched = await nativeCall("entries/match", { origin: pending.origin }, true);
    if (!matched.ok) return { ok: false, error: matched.error };
    const entries: any[] = (matched.result && matched.result.entries) || [];
    const same = entries.find(
      (entry) => String(entry.username || "").trim() === pending.username.trim(),
    );
    const params: any = {
      origin: pending.origin,
      title: pending.title,
      username: pending.username,
      password: pending.password,
    };
    if (same && same.uuid) params.uuid = same.uuid;
    const saved = await nativeCall("entries/save", params, true);
    if (!saved.ok) return { ok: false, error: saved.error };

    pendingByTab.delete(tabId);
    updateBadge();
    // Permet au content script de ne pas reproposer l'enregistrement au submit.
    void sendToTab(tabId, {
      type: "crypte:login-saved",
      username: pending.username,
      password: pending.password,
    });
    return ok({
      saved: true,
      uuid: saved.result?.uuid,
      title: saved.result?.title,
      created: Boolean(saved.result?.created),
    });
  }

  // -- Messages popup / content ----------------------------------------------

  async function handleMessage(message: any, sender: any): Promise<CrypteNativeResponse> {
    if (!message || typeof message !== "object") {
      return fail("bad_request", "message invalide");
    }
    switch (message.type) {
      case "crypte:state":
        return buildState(sender);

      case "crypte:pair": {
        const paired = await nativeCall(
          "pair/start",
          { browser: browserLabel(), label: "Crypte" },
          false,
        );
        if (!paired.ok) return { ok: false, error: paired.error };
        await storageSet({
          [STORAGE_TOKEN]: paired.result?.token,
          [STORAGE_PAIRING]: paired.result?.pairing,
        });
        return buildState(sender);
      }

      case "crypte:open-app":
        return nativeCall("app/open", null, false);

      case "crypte:fill-entry": {
        const ctx = await resolveContext(sender);
        if (!ctx.origin) return fail("unsupported", "site non pris en charge");
        const uuid = typeof message.uuid === "string" ? message.uuid : "";
        if (!uuid) return fail("bad_request", "entrée manquante");
        const credential = await nativeCall(
          "entries/credential",
          { uuid, origin: ctx.origin },
          true,
        );
        if (!credential.ok) return { ok: false, error: credential.error };
        const username = String(credential.result?.username ?? "");
        const password = String(credential.result?.password ?? "");
        if (!password) return fail("not_found", "mot de passe vide pour cette entrée");
        if (sender && sender.tab) {
          return ok({ uuid, username, password });
        }
        const filled = await sendToTab(ctx.tabId, {
          type: "crypte:fill",
          uuid,
          username,
          password,
        });
        if (!filled || filled.filled === false) {
          return fail("no_form", "aucun champ de mot de passe détecté sur cette page");
        }
        return ok({ filled: true });
      }

      case "crypte:generate-password": {
        const options =
          message.options && typeof message.options === "object"
            ? message.options
            : defaultPasswordOptions();
        return nativeCall("generate", { options }, true);
      }

      case "crypte:generate-and-fill": {
        const ctx = await resolveContext(sender);
        if (ctx.tabId === null) return fail("bad_request", "onglet introuvable");
        const generated = await nativeCall(
          "generate",
          { options: defaultPasswordOptions() },
          true,
        );
        if (!generated.ok) return { ok: false, error: generated.error };
        const password = String(generated.result?.password || "");
        if (!password) return fail("internal", "génération impossible");
        const filled = await sendToTab(ctx.tabId, {
          type: "crypte:fill-generated",
          password,
        });
        if (!filled || filled.filled === false) {
          return fail("no_form", "aucun champ de mot de passe détecté sur cette page");
        }
        return ok({ filled: true });
      }

      case "crypte:login-submitted":
      case "crypte:login-draft": {
        const ctx = await resolveContext(sender);
        if (ctx.tabId === null || !ctx.origin) {
          return fail("bad_request", "site non pris en charge");
        }
        const password = typeof message.password === "string" ? message.password : "";
        if (!password) return fail("bad_request", "mot de passe manquant");
        const username =
          typeof message.username === "string" ? message.username.trim() : "";
        const rawTitle =
          typeof message.title === "string" && message.title.trim()
            ? message.title.trim()
            : crypteDisplayHost(ctx.origin);
        const title = rawTitle.slice(0, 160);
        pendingByTab.set(ctx.tabId, {
          origin: ctx.origin,
          username,
          password,
          title,
        });
        updateBadge();
        return ok({ stored: true });
      }

      case "crypte:save-pending": {
        const ctx = await resolveContext(sender);
        return savePending(ctx.tabId);
      }

      case "crypte:ignore-pending": {
        const ctx = await resolveContext(sender);
        if (ctx.tabId !== null) {
          pendingByTab.delete(ctx.tabId);
          updateBadge();
        }
        return ok({ ignored: true });
      }

      default:
        return fail("bad_request", "action inconnue");
    }
  }

  if (typeof browser !== "undefined") {
    api.runtime.onMessage.addListener((message: any, sender: any) => {
      return handleMessage(message, sender).catch((e: any) =>
        fail("internal", String(e?.message || e)),
      );
    });
  } else {
    api.runtime.onMessage.addListener(
      (message: any, sender: any, sendResponse: (response: any) => void) => {
        handleMessage(message, sender)
          .then((response) => sendResponse(response))
          .catch((e: any) => sendResponse(fail("internal", String(e?.message || e))));
        return true;
      },
    );
  }

  if (api.tabs && api.tabs.onRemoved && typeof api.tabs.onRemoved.addListener === "function") {
    api.tabs.onRemoved.addListener((tabId: number) => {
      if (pendingByTab.delete(tabId)) updateBadge();
    });
  }
})();
