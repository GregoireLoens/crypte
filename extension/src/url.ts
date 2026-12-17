// Validation d'origine et rapprochement avec les URL d'entrées.
// Miroir exact de `crates/crypte-bridge/src/origin.rs` (testé des deux côtés).

function crypteNormalizeOrigin(raw: string): CrypteNormalizeResult {
  const trimmed = String(raw ?? "").trim();
  if (!trimmed) return { ok: false, error: "origine vide" };
  if (trimmed.length > 2048) return { ok: false, error: "origine trop longue" };
  let url: URL;
  try {
    url = new URL(trimmed);
  } catch {
    return { ok: false, error: "origine invalide" };
  }
  if (url.protocol !== "http:" && url.protocol !== "https:") {
    return { ok: false, error: "seuls les sites http et https sont pris en charge" };
  }
  if (url.username || url.password) {
    return { ok: false, error: "origine avec identifiants refusée" };
  }
  if (!url.hostname) return { ok: false, error: "origine sans hôte" };
  if (url.pathname !== "/" || url.search || url.hash) {
    return { ok: false, error: "origine avec chemin, requête ou fragment refusée" };
  }
  return { ok: true, origin: url.origin };
}

function crypteOriginFromUrl(raw: string): string | null {
  if (!raw) return null;
  try {
    const url = new URL(raw);
    if (url.protocol !== "http:" && url.protocol !== "https:") return null;
    return url.origin;
  } catch {
    return null;
  }
}

function crypteCanonicalHost(host: string): string {
  return host.replace(/\.+$/, "").toLowerCase();
}

function crypteEntryHost(raw: string): string | null {
  const trimmed = String(raw ?? "").trim();
  if (!trimmed) return null;
  let candidate = trimmed;
  if (!trimmed.includes("://")) {
    candidate = trimmed.startsWith("//") ? `https:${trimmed}` : `https://${trimmed}`;
  }
  let url: URL;
  try {
    url = new URL(candidate);
  } catch {
    return null;
  }
  if (url.protocol !== "http:" && url.protocol !== "https:") return null;
  if (!url.hostname) return null;
  return crypteCanonicalHost(url.hostname);
}

function crypteHostIsDomain(host: string): boolean {
  if (!host.includes(".") || host.startsWith("[")) return false;
  if (/^\d{1,3}(\.\d{1,3}){3}$/.test(host)) return false;
  return true;
}

function crypteUrlMatchesOrigin(entryUrl: string, normalizedOrigin: string): boolean {
  let originUrl: URL;
  try {
    originUrl = new URL(normalizedOrigin);
  } catch {
    return false;
  }
  if (originUrl.protocol !== "http:" && originUrl.protocol !== "https:") return false;
  if (!originUrl.hostname) return false;
  const originHost = crypteCanonicalHost(originUrl.hostname);
  const entryHost = crypteEntryHost(entryUrl);
  if (!entryHost) return false;
  if (originHost === entryHost) return true;
  const entryBase = entryHost.startsWith("www.") ? entryHost.slice(4) : entryHost;
  const originBase = originHost.startsWith("www.") ? originHost.slice(4) : originHost;
  if (entryBase === originBase) return true;
  if (crypteHostIsDomain(entryBase) && originBase.endsWith(`.${entryBase}`)) return true;
  if (crypteHostIsDomain(entryHost) && originBase.endsWith(`.${entryHost}`)) return true;
  return false;
}

function crypteDisplayHost(origin: string | null | undefined): string {
  if (!origin) return "Site non pris en charge";
  try {
    return new URL(origin).hostname.replace(/^www\./, "");
  } catch {
    return origin;
  }
}
