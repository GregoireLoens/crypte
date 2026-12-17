// Popup de l'extension : état de la connexion à Crypte, entrées du site actif,
// remplissage, génération inline et enregistrement d'une connexion en attente.

(() => {
  const api: any = typeof browser !== "undefined" ? browser : chrome;

  function byId(id: string): HTMLElement {
    const el = document.getElementById(id);
    if (!el) throw new Error(`élément manquant : ${id}`);
    return el;
  }

  const views = [
    "state-loading",
    "state-unpaired",
    "state-locked",
    "state-unavailable",
    "state-unsupported",
    "state-error",
    "state-ready",
  ];

  let currentState: any = null;
  let messageTimer: number | null = null;

  function showView(id: string): void {
    for (const view of views) {
      byId(view).hidden = view !== id;
    }
  }

  function setMessage(text: string, isError = false): void {
    const el = byId("message");
    if (!text) {
      el.hidden = true;
      el.textContent = "";
      el.classList.remove("message--error");
      return;
    }
    el.hidden = false;
    el.textContent = text;
    el.classList.toggle("message--error", isError);
    if (messageTimer !== null) window.clearTimeout(messageTimer);
    messageTimer = window.setTimeout(() => setMessage(""), 5000);
  }

  async function send(message: any): Promise<CrypteNativeResponse> {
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
    switch (error && error.code) {
      case "locked":
        return "Coffre verrouillé — déverrouillez Crypte.";
      case "not_paired":
        return "Extension non connectée.";
      case "app_unavailable":
        return "Application Crypte injoignable.";
      case "denied":
        return "Demande refusée dans Crypte.";
      case "no_form":
        return "Aucun champ de mot de passe détecté sur cette page.";
      default:
        return (error && error.message) || "Erreur inattendue.";
    }
  }

  async function withBusy(button: HTMLButtonElement, task: () => Promise<void>): Promise<void> {
    if (button.disabled) return;
    const label = button.textContent;
    button.disabled = true;
    try {
      await task();
    } finally {
      button.disabled = false;
      button.textContent = label;
    }
  }

  function renderEntries(entries: any[]): void {
    const list = byId("entries-list");
    list.replaceChildren();
    const count = byId("entries-count");
    count.textContent = `${entries.length} entrée${entries.length > 1 ? "s" : ""}`;
    byId("no-entries").hidden = entries.length > 0;
    for (const entry of entries) {
      const li = document.createElement("li");
      const button = document.createElement("button");
      button.type = "button";
      button.className = "entry";
      button.dataset.uuid = String(entry.uuid || "");
      const title = document.createElement("span");
      title.className = "entry-title";
      title.textContent = String(entry.title || "Sans titre");
      button.appendChild(title);
      if (entry.username) {
        const user = document.createElement("span");
        user.className = "entry-user";
        user.textContent = String(entry.username);
        button.appendChild(user);
      }
      button.addEventListener("click", () => {
        void withBusy(button, async () => {
          const response = await send({
            type: "crypte:fill-entry",
            uuid: String(entry.uuid || ""),
          });
          if (response.ok) {
            window.close();
          } else {
            setMessage(errorMessage(response.error), true);
          }
        });
      });
      li.appendChild(button);
      list.appendChild(li);
    }
  }

  function renderPending(pending: any): void {
    const card = byId("pending-card");
    if (!pending) {
      card.hidden = true;
      return;
    }
    card.hidden = false;
    const host = crypteDisplayHost(pending.origin);
    const who = pending.username ? ` (${pending.username})` : "";
    byId("pending-desc").textContent = `Enregistrer « ${pending.title} »${who} pour ${host} dans le coffre ?`;
  }

  function renderState(response: CrypteNativeResponse): void {
    if (!response.ok) {
      byId("error-text").textContent = errorMessage(response.error);
      showView("state-error");
      return;
    }
    const state = response.result || {};
    currentState = state;
    byId("site").textContent = state.origin
      ? crypteDisplayHost(state.origin)
      : "Coffre local-first";
    switch (state.state) {
      case "ready":
        renderPending(state.pending || null);
        renderEntries(Array.isArray(state.entries) ? state.entries : []);
        showView("state-ready");
        break;
      case "unpaired":
        showView("state-unpaired");
        break;
      case "locked":
        showView("state-locked");
        break;
      case "app_unavailable":
        showView("state-unavailable");
        break;
      case "unsupported":
        showView("state-unsupported");
        break;
      default:
        byId("error-text").textContent = errorMessage(
          state.error || { message: "Erreur de l’application Crypte." },
        );
        showView("state-error");
    }
  }

  async function loadState(showSpinner = true): Promise<void> {
    if (showSpinner) showView("state-loading");
    const response = await send({ type: "crypte:state" });
    renderState(response);
  }

  const btnPair = byId("btn-pair") as HTMLButtonElement;
  btnPair.addEventListener("click", () => {
    void withBusy(btnPair, async () => {
      btnPair.textContent = "Demande envoyée… Autorisez dans Crypte";
      setMessage("");
      const response = await send({ type: "crypte:pair" });
      if (response.ok) {
        renderState(response);
      } else {
        const code = response.error && response.error.code;
        if (code === "locked") showView("state-locked");
        else if (code === "app_unavailable") showView("state-unavailable");
        else showView("state-unpaired");
        setMessage(errorMessage(response.error), true);
      }
    });
  });

  for (const id of ["btn-open-app", "btn-open-locked"]) {
    const button = byId(id) as HTMLButtonElement;
    button.addEventListener("click", () => {
      void withBusy(button, async () => {
        setMessage("");
        const response = await send({ type: "crypte:open-app" });
        if (response.ok) {
          setMessage(
            "Crypte est lancé ou au premier plan. Déverrouillez le coffre puis cliquez sur Actualiser.",
          );
        } else {
          setMessage(errorMessage(response.error), true);
        }
      });
    });
  }

  for (const id of ["btn-retry", "btn-refresh-locked", "btn-retry-error"]) {
    const button = byId(id) as HTMLButtonElement;
    button.addEventListener("click", () => {
      void withBusy(button, async () => {
        setMessage("");
        await loadState();
      });
    });
  }

  const btnGenerate = byId("btn-generate") as HTMLButtonElement;
  btnGenerate.addEventListener("click", () => {
    void withBusy(btnGenerate, async () => {
      setMessage("");
      const response = await send({ type: "crypte:generate-and-fill" });
      if (response.ok) {
        window.close();
      } else {
        setMessage(errorMessage(response.error), true);
      }
    });
  });

  const btnSavePending = byId("btn-save-pending") as HTMLButtonElement;
  btnSavePending.addEventListener("click", () => {
    void withBusy(btnSavePending, async () => {
      setMessage("");
      const response = await send({ type: "crypte:save-pending" });
      if (response.ok && response.result && response.result.saved) {
        setMessage("Connexion enregistrée dans Crypte.");
        await loadState(false);
      } else if (response.ok) {
        setMessage("Aucune connexion en attente.");
        await loadState(false);
      } else {
        setMessage(errorMessage(response.error), true);
      }
    });
  });

  const btnIgnorePending = byId("btn-ignore-pending") as HTMLButtonElement;
  btnIgnorePending.addEventListener("click", () => {
    void withBusy(btnIgnorePending, async () => {
      setMessage("");
      const response = await send({ type: "crypte:ignore-pending" });
      if (!response.ok) {
        setMessage(errorMessage(response.error), true);
        return;
      }
      await loadState(false);
    });
  });

  void currentState;
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => {
      void loadState();
    });
  } else {
    void loadState();
  }
})();
