// Content script : détection des formulaires de connexion, bouton flottant
// « Crypte », panneau de remplissage / génération et proposition d'enregistrer
// la connexion (après soumission ou génération). Aucun secret n'est écrit
// dans le DOM en dehors des champs remplis, ni envoyé à la page.

(() => {
  const api: any = typeof browser !== "undefined" ? browser : chrome;

  interface PendingCredential {
    username: string;
    password: string;
    title: string;
  }

  interface CredentialRef {
    username: string;
    password: string;
  }

  let activeField: HTMLInputElement | null = null;
  let lastFilled: CredentialRef | null = null;
  let savedCredential: CredentialRef | null = null;
  let lastPending: PendingCredential | null = null;

  let panelHost: HTMLElement | null = null;
  let panelMount: HTMLElement | null = null;
  let triggerButton: HTMLButtonElement | null = null;
  let panel: HTMLElement | null = null;
  let panelOpen = false;
  let panelLoading = false;
  let panelBusy = false;
  let panelState: any = null;
  let panelError = "";
  let panelNotice = "";

  let bannerHost: HTMLElement | null = null;
  let bannerMount: HTMLElement | null = null;
  let bannerTimer: number | null = null;

  // -- Communication arrière-plan ---------------------------------------------

  async function runtimeSend(message: any): Promise<any> {
    try {
      const response = await api.runtime.sendMessage(message);
      if (!response || typeof response !== "object") {
        return { ok: false, error: { code: "internal", message: "réponse vide" } };
      }
      return response;
    } catch (e: any) {
      return {
        ok: false,
        error: { code: "internal", message: String(e?.message || e) },
      };
    }
  }

  function errorMessage(error: any): string {
    const code = error && error.code;
    switch (code) {
      case "locked":
        return "Coffre verrouillé — déverrouillez Crypte.";
      case "not_paired":
        return "Extension non connectée — cliquez sur « Connecter Crypte ».";
      case "app_unavailable":
        return "Application Crypte injoignable (lancez-la ou ouvrez-la).";
      case "denied":
        return "Accès refusé par Crypte.";
      case "no_form":
        return "Aucun champ de mot de passe détecté sur cette page.";
      default:
        return (error && error.message) || "Erreur inattendue.";
    }
  }

  function siteTitle(): string {
    const title = (document.title || "").trim();
    if (title) return title.slice(0, 120);
    try {
      return location.hostname.slice(0, 120);
    } catch {
      return "Connexion";
    }
  }

  // -- Détection des champs ----------------------------------------------------

  function isVisible(input: HTMLInputElement): boolean {
    if (input.disabled || input.readOnly) return false;
    const type = (input.type || "text").toLowerCase();
    if (
      ["hidden", "submit", "button", "checkbox", "radio", "file", "image", "reset"].includes(type)
    ) {
      return false;
    }
    const style = window.getComputedStyle(input);
    if (style.display === "none" || style.visibility === "hidden") return false;
    const rect = input.getBoundingClientRect();
    return rect.width > 0 && rect.height > 0;
  }

  function isPasswordField(input: HTMLInputElement): boolean {
    return (input.type || "").toLowerCase() === "password";
  }

  function isUsernameField(input: HTMLInputElement): boolean {
    if (isPasswordField(input)) return false;
    const type = (input.type || "text").toLowerCase();
    if (!["text", "email", "tel", ""].includes(type)) return false;
    const autocomplete = (input.getAttribute("autocomplete") || "").toLowerCase();
    if (autocomplete.includes("username") || autocomplete.includes("email")) return true;
    const hint = [input.name, input.id, input.placeholder, input.getAttribute("aria-label") || ""]
      .join(" ")
      .toLowerCase();
    return /user|login|identifiant|email|e-mail|courriel|account|compte|adresse/.test(hint);
  }

  function scopeOf(anchor: Element | null): ParentNode {
    return (anchor && anchor.closest && anchor.closest("form")) || document;
  }

  function visibleInputs(scope: ParentNode): HTMLInputElement[] {
    return Array.from(scope.querySelectorAll("input")).filter((input) =>
      isVisible(input),
    );
  }

  function visiblePasswordInputs(scope: ParentNode): HTMLInputElement[] {
    return visibleInputs(scope).filter(isPasswordField);
  }

  function isLoginField(input: HTMLInputElement): boolean {
    if (isPasswordField(input)) return true;
    if (!isUsernameField(input)) return false;
    return visiblePasswordInputs(scopeOf(input)).length > 0;
  }

  function comesBefore(a: Node, b: Node): boolean {
    if (a === b) return true;
    const position = a.compareDocumentPosition(b);
    return Boolean(position & Node.DOCUMENT_POSITION_FOLLOWING);
  }

  function findUsernameInput(passwordField: HTMLInputElement): HTMLInputElement | null {
    const scope = scopeOf(passwordField);
    const inputs = visibleInputs(scope);
    const before = inputs.filter(
      (input) => input !== passwordField && comesBefore(input, passwordField),
    );
    const preferred = before.find((input) => {
      const autocomplete = (input.getAttribute("autocomplete") || "").toLowerCase();
      return autocomplete.includes("username") || autocomplete.includes("email");
    });
    if (preferred) return preferred;
    const hinted = before.find(isUsernameField);
    if (hinted) return hinted;
    return (
      before.find((input) => {
        const type = (input.type || "text").toLowerCase();
        return type === "email" || type === "text";
      }) || null
    );
  }

  function findTargetPassword(anchor: HTMLInputElement | null): HTMLInputElement | null {
    if (anchor && isPasswordField(anchor)) return anchor;
    const scope = scopeOf(anchor);
    const passwords = visiblePasswordInputs(scope);
    if (passwords.length === 0) return null;
    if (anchor) {
      const after = passwords.find((field) => comesBefore(anchor, field));
      if (after) return after;
    }
    return passwords[0];
  }

  function setNativeValue(input: HTMLInputElement, value: string): void {
    try {
      const descriptor = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
      if (descriptor && typeof descriptor.set === "function") {
        descriptor.set.call(input, value);
      } else {
        input.value = value;
      }
    } catch {
      input.value = value;
    }
    input.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
    input.dispatchEvent(new Event("change", { bubbles: true, composed: true }));
  }

  function fillCredentials(
    username: string,
    password: string,
    anchor: HTMLInputElement | null,
  ): boolean {
    const passwordField = findTargetPassword(anchor);
    if (!passwordField) return false;
    let usernameField: HTMLInputElement | null = null;
    if (anchor && isUsernameField(anchor)) usernameField = anchor;
    if (!usernameField) usernameField = findUsernameInput(passwordField);
    if (usernameField && username) setNativeValue(usernameField, username);
    setNativeValue(passwordField, password);
    return true;
  }

  function fillGeneratedPassword(
    password: string,
    anchor: HTMLInputElement | null,
  ): boolean {
    const scope = scopeOf(anchor);
    const all = visiblePasswordInputs(scope);
    if (all.length === 0) return false;
    // Ne pas écraser un champ « mot de passe actuel » dans un changement de mot de passe.
    const candidates = all.filter(
      (field) => (field.getAttribute("autocomplete") || "").toLowerCase() !== "current-password",
    );
    const targets = candidates.length > 0 ? candidates : all;
    for (const field of targets) setNativeValue(field, password);
    return true;
  }

  function currentUsername(anchor: HTMLInputElement | null): string {
    if (anchor && isUsernameField(anchor)) return anchor.value.trim();
    const passwordField = findTargetPassword(anchor);
    const field = passwordField ? findUsernameInput(passwordField) : null;
    return field ? field.value.trim() : "";
  }

  // -- Ombre (shadow DOM) : styles isolés de la page --------------------------

  const STYLE_TEXT = `
    :host { all: initial; }
    * { box-sizing: border-box; }
    button { font: 500 13px/1.2 "Roboto", system-ui, -apple-system, "Segoe UI", sans-serif; }
    .trigger {
      display: inline-flex; align-items: center; gap: 6px;
      padding: 6px 10px; border-radius: 999px; border: 1px solid #c5d3ee;
      background: #ffffff; color: #0b3d91; cursor: pointer; font-weight: 700;
      box-shadow: 0 2px 8px rgb(10 30 70 / .22);
    }
    .trigger:hover { background: #eef4ff; }
    .trigger:focus-visible, .link:focus-visible, .entry:focus-visible, .btn:focus-visible {
      outline: 2px solid #0b57d0; outline-offset: 2px;
    }
    .panel {
      width: 320px; max-width: calc(100vw - 20px); max-height: 360px; overflow: auto;
      border-radius: 14px; border: 1px solid #c5d3ee; background: #ffffff;
      color: #111827; box-shadow: 0 10px 28px rgb(10 30 70 / .28);
      font: 400 13px/1.45 "Roboto", system-ui, -apple-system, "Segoe UI", sans-serif;
    }
    .head { display:flex; align-items:center; justify-content:space-between; gap:8px;
      padding: 10px 12px; border-bottom: 1px solid #e5eaf3; }
    .title { font-weight: 700; color: #0b3d91; font-size: 14px; }
    .close { border: 0; background: transparent; color: #4b5563; cursor: pointer;
      font-size: 16px; line-height: 1; padding: 4px 6px; border-radius: 6px; }
    .close:hover { background: #eef2f9; }
    .body { padding: 10px 12px 12px; display: flex; flex-direction: column; gap: 8px; }
    .muted { color: #4b5563; font-size: 12px; }
    .error { color: #b3261e; font-size: 12px; }
    .notice { color: #0b57d0; font-size: 12px; }
    .entries { display: flex; flex-direction: column; gap: 4px; }
    .entry { text-align: left; border: 1px solid #dbe3f0; background: #f8faff;
      border-radius: 10px; padding: 8px 10px; cursor: pointer; display: flex;
      flex-direction: column; gap: 2px; color: #111827; }
    .entry:hover { background: #eaf1ff; }
    .entry-title { font-weight: 700; overflow-wrap: anywhere; }
    .entry-user { color: #4b5563; font-size: 12px; overflow-wrap: anywhere; }
    .actions { display: flex; gap: 6px; flex-wrap: wrap; }
    .btn { border: 1px solid #c5d3ee; background: #ffffff; color: #0b3d91;
      border-radius: 999px; padding: 7px 12px; cursor: pointer; }
    .btn:hover:not(:disabled) { background: #eef4ff; }
    .btn.primary { background: #0b57d0; border-color: #0b57d0; color: #ffffff; }
    .btn.primary:hover:not(:disabled) { background: #0a4bb5; }
    .btn:disabled { opacity: .55; cursor: default; }
    .banner { display: flex; align-items: center; gap: 10px; max-width: min(420px, calc(100vw - 24px));
      padding: 10px 12px; border-radius: 12px; border: 1px solid #c5d3ee; background: #ffffff;
      color: #111827; box-shadow: 0 8px 24px rgb(10 30 70 / .28);
      font: 400 13px/1.4 "Roboto", system-ui, -apple-system, "Segoe UI", sans-serif; }
    .banner-text { flex: 1; min-width: 0; overflow-wrap: anywhere; }
    .banner-actions { display: flex; gap: 6px; flex: none; }
  `;

  function createHost(id: string): { host: HTMLElement; mount: HTMLElement } {
    const host = document.createElement("div");
    host.setAttribute("data-crypte-extension", id);
    host.style.setProperty("position", "fixed", "important");
    host.style.setProperty("z-index", "2147483646", "important");
    host.style.setProperty("display", "none", "important");
    const root = host.attachShadow({ mode: "closed" });
    try {
      // Feuille adoptée : contourne les CSP de page bloquant les <style> inline.
      const sheet = new CSSStyleSheet();
      sheet.replaceSync(STYLE_TEXT);
      root.adoptedStyleSheets = [sheet];
    } catch {
      const style = document.createElement("style");
      style.textContent = STYLE_TEXT;
      root.appendChild(style);
    }
    // Conteneur dédié : on peut vider l'UI sans toucher au style de repli.
    const mount = document.createElement("div");
    root.appendChild(mount);
    (document.documentElement || document.body).appendChild(host);
    return { host, mount };
  }

  function positionHost(rect: DOMRect): void {
    if (!panelHost) return;
    const panelWidth = 320;
    const margin = 8;
    const maxLeft = Math.max(margin, window.innerWidth - panelWidth - margin);
    const left = Math.max(margin, Math.min(rect.left, maxLeft));
    let top = rect.bottom + 6;
    if (panelOpen) {
      const estimated = 280;
      if (top + estimated > window.innerHeight) {
        top = Math.max(margin, rect.top - estimated - 6);
      }
    }
    panelHost.style.setProperty("left", `${Math.round(left)}px`, "important");
    panelHost.style.setProperty("top", `${Math.round(top)}px`, "important");
  }

  function ensurePanelHost(): void {
    if (panelHost) return;
    const created = createHost("panel");
    panelHost = created.host;
    panelMount = created.mount;
  }

  function hidePanel(): void {
    panelOpen = false;
    panelBusy = false;
    panelError = "";
    panelNotice = "";
    activeField = null;
    if (panelHost) panelHost.style.setProperty("display", "none", "important");
  }

  function showTrigger(field: HTMLInputElement): void {
    ensurePanelHost();
    activeField = field;
    panelOpen = false;
    panelBusy = false;
    panelError = "";
    panelNotice = "";
    if (!panelMount || !panelHost) return;
    panelMount.replaceChildren();
    const button = document.createElement("button");
    button.type = "button";
    button.className = "trigger";
    button.textContent = "Crypte";
    button.title = "Remplir avec Crypte";
    button.setAttribute("aria-label", "Remplir avec Crypte");
    button.addEventListener("pointerdown", (event) => event.preventDefault());
    button.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      openPanel();
    });
    triggerButton = button;
    panel = null;
    panelMount.appendChild(button);
    panelHost.style.setProperty("display", "block", "important");
    positionHost(field.getBoundingClientRect());
  }

  function appendText(parent: HTMLElement, tag: string, className: string, text: string): HTMLElement {
    const el = document.createElement(tag);
    if (className) el.className = className;
    el.textContent = text;
    parent.appendChild(el);
    return el;
  }

  function appendButton(
    parent: HTMLElement,
    label: string,
    className: string,
    onClick: () => void,
  ): HTMLButtonElement {
    const button = document.createElement("button");
    button.type = "button";
    button.className = className;
    button.textContent = label;
    button.disabled = panelBusy;
    button.addEventListener("pointerdown", (event) => event.preventDefault());
    button.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      onClick();
    });
    parent.appendChild(button);
    return button;
  }

  async function openPanel(): Promise<void> {
    panelOpen = true;
    panelError = "";
    panelNotice = "";
    panelBusy = false;
    panelLoading = true;
    panelState = null;
    renderPanel();
    await refreshPanel();
  }

  async function refreshPanel(): Promise<void> {
    panelLoading = true;
    renderPanel();
    const response = await runtimeSend({ type: "crypte:state" });
    panelLoading = false;
    if (response.ok) {
      panelState = response.result;
    } else {
      panelState = { state: "error", error: response.error };
    }
    panelError = "";
    renderPanel();
  }

  function renderPanel(): void {
    if (!panelMount || !panelHost) return;
    panelMount.replaceChildren();
    const panelEl = document.createElement("div");
    panelEl.className = "panel";
    panelEl.setAttribute("role", "dialog");
    panelEl.setAttribute("aria-label", "Crypte");

    const head = document.createElement("div");
    head.className = "head";
    const title = document.createElement("span");
    title.className = "title";
    title.textContent = "Crypte";
    const close = document.createElement("button");
    close.type = "button";
    close.className = "close";
    close.textContent = "✕";
    close.setAttribute("aria-label", "Fermer le panneau Crypte");
    close.addEventListener("pointerdown", (event) => event.preventDefault());
    close.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      hidePanel();
    });
    head.appendChild(title);
    head.appendChild(close);
    panelEl.appendChild(head);

    const body = document.createElement("div");
    body.className = "body";
    panelEl.appendChild(body);

    if (panelError) appendText(body, "p", "error", panelError);
    if (panelNotice) appendText(body, "p", "notice", panelNotice);

    if (panelLoading) {
      appendText(body, "p", "muted", "Connexion à Crypte…");
    } else if (panelBusy) {
      appendText(body, "p", "muted", "En attente de Crypte… Autorisez la demande dans l’application si nécessaire.");
    } else {
      const state = panelState || { state: "error", error: { message: "état indisponible" } };
      switch (state.state) {
        case "unpaired":
          appendText(body, "p", "muted", "Extension non connectée à Crypte.");
          appendButton(body, "Connecter Crypte", "btn primary", () => void connectFromPanel());
          break;
        case "locked":
          appendText(body, "p", "muted", "Coffre verrouillé.");
          appendButton(body, "Ouvrir Crypte", "btn primary", () => void openApp());
          appendButton(body, "Actualiser", "btn", () => void refreshPanel());
          break;
        case "app_unavailable":
          appendText(body, "p", "muted", "Application Crypte injoignable.");
          appendText(
            body,
            "p",
            "muted",
            (state.error && state.error.message) || "Lancez Crypte puis réessayez.",
          );
          appendButton(body, "Lancer Crypte", "btn primary", () => void openApp());
          appendButton(body, "Actualiser", "btn", () => void refreshPanel());
          break;
        case "unsupported":
          appendText(body, "p", "muted", "Site non pris en charge (http et https uniquement).");
          break;
        case "ready": {
          const entries: any[] = Array.isArray(state.entries) ? state.entries : [];
          if (entries.length === 0) {
            appendText(body, "p", "muted", "Aucune entrée pour ce site.");
          } else {
            const list = document.createElement("div");
            list.className = "entries";
            for (const entry of entries) {
              const item = document.createElement("button");
              item.type = "button";
              item.className = "entry";
              item.addEventListener("pointerdown", (event) => event.preventDefault());
              item.addEventListener("click", (event) => {
                event.preventDefault();
                event.stopPropagation();
                void fillEntryInline(String(entry.uuid || ""));
              });
              appendText(item, "span", "entry-title", String(entry.title || "Sans titre"));
              if (entry.username) {
                appendText(item, "span", "entry-user", String(entry.username));
              }
              list.appendChild(item);
            }
            body.appendChild(list);
          }
          appendButton(body, "Générer un mot de passe", "btn primary", () => void generateInline());
          appendButton(body, "Actualiser", "btn", () => void refreshPanel());
          break;
        }
        default:
          appendText(
            body,
            "p",
            "error",
            errorMessage(state.error || { message: "état inconnu" }),
          );
          appendButton(body, "Réessayer", "btn", () => void refreshPanel());
      }
    }

    panel = panelEl;
    panelMount.appendChild(panelEl);
    panelHost.style.setProperty("display", "block", "important");
    if (activeField && activeField.isConnected) {
      positionHost(activeField.getBoundingClientRect());
    }
  }

  async function connectFromPanel(): Promise<void> {
    panelBusy = true;
    panelError = "";
    panelNotice = "";
    renderPanel();
    const response = await runtimeSend({ type: "crypte:pair" });
    panelBusy = false;
    if (response.ok) {
      panelState = response.result;
    } else {
      panelError = errorMessage(response.error);
    }
    renderPanel();
  }

  async function openApp(): Promise<void> {
    panelBusy = true;
    panelError = "";
    panelNotice = "";
    renderPanel();
    const response = await runtimeSend({ type: "crypte:open-app" });
    panelBusy = false;
    if (response.ok) {
      panelNotice = "Ouvrez Crypte et déverrouillez le coffre, puis cliquez sur Actualiser.";
    } else {
      panelError = errorMessage(response.error);
    }
    renderPanel();
  }

  async function fillEntryInline(uuid: string): Promise<void> {
    panelBusy = true;
    panelError = "";
    renderPanel();
    const response = await runtimeSend({ type: "crypte:fill-entry", uuid });
    panelBusy = false;
    if (!response.ok) {
      panelError = errorMessage(response.error);
      renderPanel();
      return;
    }
    const username = String(response.result?.username ?? "");
    const password = String(response.result?.password ?? "");
    const anchor = activeField;
    const filled = fillCredentials(username, password, anchor);
    if (!filled) {
      panelError = "Aucun champ de mot de passe détecté dans ce formulaire.";
      renderPanel();
      return;
    }
    lastFilled = { username, password };
    hidePanel();
  }

  async function generateInline(): Promise<void> {
    panelBusy = true;
    panelError = "";
    renderPanel();
    const response = await runtimeSend({ type: "crypte:generate-password" });
    if (!response.ok) {
      panelBusy = false;
      panelError = errorMessage(response.error);
      renderPanel();
      return;
    }
    const password = String(response.result?.password ?? "");
    const anchor = activeField;
    const filled = password ? fillGeneratedPassword(password, anchor) : false;
    panelBusy = false;
    if (!filled) {
      panelError = "Aucun champ de mot de passe détecté dans ce formulaire.";
      renderPanel();
      return;
    }
    const username = currentUsername(anchor);
    const title = siteTitle();
    const pending: PendingCredential = { username, password, title };
    lastPending = pending;
    const draft = await runtimeSend({
      type: "crypte:login-draft",
      username,
      password,
      title,
    });
    hidePanel();
    if (draft.ok && draft.result && draft.result.stored) {
      showSaveBanner(pending, "Mot de passe généré. Enregistrer dans Crypte ?");
    }
  }

  // -- Bandeau d'enregistrement ------------------------------------------------

  function ensureBannerHost(): void {
    if (bannerHost) return;
    const created = createHost("banner");
    bannerHost = created.host;
    bannerMount = created.mount;
    bannerHost.style.setProperty("right", "14px", "important");
    bannerHost.style.setProperty("bottom", "14px", "important");
  }

  function hideBanner(): void {
    if (bannerTimer !== null) {
      window.clearTimeout(bannerTimer);
      bannerTimer = null;
    }
    if (bannerHost) bannerHost.style.setProperty("display", "none", "important");
    bannerMount?.replaceChildren();
  }

  function showBanner(
    text: string,
    buttons: Array<{ label: string; primary?: boolean; run: () => void }>,
    autoHideMs = 0,
  ): void {
    ensureBannerHost();
    if (!bannerHost || !bannerMount) return;
    bannerMount.replaceChildren();
    if (bannerTimer !== null) {
      window.clearTimeout(bannerTimer);
      bannerTimer = null;
    }
    const banner = document.createElement("div");
    banner.className = "banner";
    banner.setAttribute("role", "status");
    const textEl = document.createElement("span");
    textEl.className = "banner-text";
    textEl.textContent = text;
    banner.appendChild(textEl);
    if (buttons.length > 0) {
      const actions = document.createElement("div");
      actions.className = "banner-actions";
      for (const spec of buttons) {
        const button = document.createElement("button");
        button.type = "button";
        button.className = spec.primary ? "btn primary" : "btn";
        button.textContent = spec.label;
        button.addEventListener("pointerdown", (event) => event.preventDefault());
        button.addEventListener("click", (event) => {
          event.preventDefault();
          event.stopPropagation();
          spec.run();
        });
        actions.appendChild(button);
      }
      banner.appendChild(actions);
    }
    bannerMount.appendChild(banner);
    bannerHost.style.setProperty("display", "block", "important");
    if (autoHideMs > 0) {
      bannerTimer = window.setTimeout(() => hideBanner(), autoHideMs);
    }
  }

  function showSaveBanner(pending: PendingCredential, text: string): void {
    showBanner(text, [
      { label: "Plus tard", run: () => hideBanner() },
      { label: "Enregistrer", primary: true, run: () => void savePendingFromBanner(pending) },
    ]);
  }

  async function savePendingFromBanner(pending: PendingCredential): Promise<void> {
    const response = await runtimeSend({ type: "crypte:save-pending" });
    if (response.ok && response.result && response.result.saved) {
      savedCredential = { username: pending.username, password: pending.password };
      lastPending = null;
      showBanner("Connexion enregistrée dans Crypte.", [], 2200);
    } else if (response.ok && response.result && response.result.saved === false) {
      hideBanner();
    } else {
      showBanner(`Enregistrement impossible : ${errorMessage(response.error)}`, [
        { label: "Fermer", run: () => hideBanner() },
      ]);
    }
  }

  // -- Écoute des événements ---------------------------------------------------

  document.addEventListener(
    "focusin",
    (event) => {
      const target = event.target;
      if (!(target instanceof HTMLInputElement)) return;
      if (!isLoginField(target)) return;
      window.setTimeout(() => {
        if (target.isConnected && isLoginField(target)) showTrigger(target);
      }, 0);
    },
    true,
  );

  document.addEventListener(
    "pointerdown",
    (event) => {
      if (!panelHost) return;
      if (event.composedPath().includes(panelHost)) return;
      hidePanel();
    },
    true,
  );

  document.addEventListener(
    "keydown",
    (event) => {
      if (event.key === "Escape" && panelOpen) hidePanel();
    },
    true,
  );

  function reposition(): void {
    if (!panelHost || !activeField || !activeField.isConnected) {
      if (panelHost && panelHost.style.getPropertyValue("display") !== "none") hidePanel();
      return;
    }
    positionHost(activeField.getBoundingClientRect());
  }
  window.addEventListener("scroll", reposition, true);
  window.addEventListener("resize", reposition, true);

  // Capture des soumissions de formulaires de connexion (sans bloquer l'envoi).
  document.addEventListener(
    "submit",
    (event) => {
      try {
        const form = event.target;
        if (!(form instanceof HTMLFormElement)) return;
        const passwordFields = visiblePasswordInputs(form);
        if (passwordFields.length === 0) return;
        const passwordField = passwordFields.find((field) => field.value) || passwordFields[0];
        const password = passwordField ? passwordField.value : "";
        if (!password) return;
        const usernameField = findUsernameInput(passwordField);
        const username = usernameField ? usernameField.value.trim() : "";
        if (
          savedCredential &&
          savedCredential.username === username &&
          savedCredential.password === password
        ) {
          return;
        }
        if (
          lastFilled &&
          lastFilled.username === username &&
          lastFilled.password === password
        ) {
          // Identifiants déjà enregistrés dans Crypte et inchangés.
          return;
        }
        const title = siteTitle();
        const pending: PendingCredential = { username, password, title };
        lastPending = pending;
        void runtimeSend({
          type: "crypte:login-submitted",
          username,
          password,
          title,
        }).then((response) => {
          if (response.ok && response.result && response.result.stored) {
            showSaveBanner(pending, "Enregistrer cette connexion dans Crypte ?");
          }
        });
      } catch {
        // Ne jamais bloquer la soumission du site.
      }
    },
    true,
  );

  // -- Messages du background / popup -----------------------------------------

  function handleTabMessage(message: any): any {
    if (!message || typeof message !== "object") return { ok: false };
    switch (message.type) {
      case "crypte:get-origin":
        return { origin: location.origin };
      case "crypte:fill": {
        const anchor = activeField || document.activeElement;
        const field = anchor instanceof HTMLInputElement ? anchor : null;
        const username = String(message.username ?? "");
        const password = String(message.password ?? "");
        const filled = fillCredentials(username, password, field);
        if (filled) lastFilled = { username, password };
        return { filled };
      }
      case "crypte:fill-generated": {
        const anchor = activeField || document.activeElement;
        const field = anchor instanceof HTMLInputElement ? anchor : null;
        const password = String(message.password ?? "");
        const filled = password ? fillGeneratedPassword(password, field) : false;
        if (filled) {
          const username = currentUsername(field);
          const title = siteTitle();
          const pending: PendingCredential = { username, password, title };
          lastPending = pending;
          void runtimeSend({
            type: "crypte:login-draft",
            username,
            password,
            title,
          }).then((response) => {
            if (response.ok && response.result && response.result.stored) {
              showSaveBanner(pending, "Mot de passe généré. Enregistrer dans Crypte ?");
            }
          });
        }
        return { filled };
      }
      case "crypte:login-saved": {
        const username = String(message.username ?? "");
        const password = String(message.password ?? "");
        if (password) savedCredential = { username, password };
        lastPending = null;
        hideBanner();
        return { ok: true };
      }
      default:
        return { ok: false };
    }
  }

  if (typeof browser !== "undefined") {
    api.runtime.onMessage.addListener((message: any) => {
      return Promise.resolve(handleTabMessage(message));
    });
  } else {
    api.runtime.onMessage.addListener((message: any, _sender: any, sendResponse: any) => {
      sendResponse(handleTabMessage(message));
      return false;
    });
  }
})();
