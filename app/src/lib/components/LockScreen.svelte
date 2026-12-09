<script lang="ts">
  import { open as openDialog, save } from "@tauri-apps/plugin-dialog";
  import * as api from "$lib/api";
  import Icon from "./Icon.svelte";
  import SchemeSelect from "./SchemeSelect.svelte";

  let { onUnlocked }: { onUnlocked: () => void } = $props();

  let mode = $state<"choose" | "open" | "create">("choose");
  let path = $state("");
  let password = $state("");
  let confirm = $state("");
  let error = $state("");
  let busy = $state(false);

  async function pickExisting() {
    const selected = await openDialog({
      title: "Ouvrir un coffre",
      filters: [{ name: "Coffres KeePass", extensions: ["kdbx"] }],
      multiple: false,
    });
    if (typeof selected === "string") {
      path = selected;
      mode = "open";
    }
  }

  async function pickNew() {
    const target = await save({
      title: "Créer un coffre",
      defaultPath: "coffre.kdbx",
      filters: [{ name: "Coffres KeePass", extensions: ["kdbx"] }],
    });
    if (target) {
      path = target;
      mode = "create";
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    error = "";
    if (!password) {
      error = "Le mot de passe maître est requis.";
      return;
    }
    if (mode === "create" && password !== confirm) {
      error = "Les mots de passe ne correspondent pas.";
      return;
    }
    busy = true;
    try {
      if (mode === "create") {
        await api.vaultCreate(path, password);
      } else {
        await api.vaultOpen(path, password);
      }
      onUnlocked();
    } catch (e) {
      error = String(e);
      password = "";
      confirm = "";
    } finally {
      busy = false;
    }
  }
</script>

<main class="lock grid-bg">
  <div class="scheme-slot">
    <SchemeSelect />
  </div>

  {#if mode === "choose"}
    <div class="panel card">
      <img
        class="mark mark-light"
        src="/logo/crypte-icon.svg"
        alt=""
        aria-hidden="true"
        width="56"
        height="56"
      />
      <img
        class="mark mark-dark"
        src="/logo/crypte-icon-monochrome-inverse.svg"
        alt=""
        aria-hidden="true"
        width="56"
        height="56"
      />
      <h1>Crypte</h1>
      <p class="muted tagline">Gestionnaire de mots de passe local, compatible KeePass.</p>
      <div class="actions">
        <button class="btn filled" onclick={pickExisting}>
          <Icon name="unlock" />Ouvrir un coffre…
        </button>
        <button class="btn tonal" onclick={pickNew}>Créer un coffre…</button>
      </div>
    </div>
  {:else}
    <form class="panel card" onsubmit={submit}>
      <h1 class="form-title">{mode === "create" ? "Nouveau coffre" : "Coffre verrouillé"}</h1>
      <p class="muted mono filename" title={path}>{path}</p>

      {#if error}
        <div class="error-banner">
          <Icon name="alert" />
          <span>{error}</span>
        </div>
      {/if}

      <div class="field">
        <label class="field-label" for="pw">Mot de passe maître</label>
        <!-- svelte-ignore a11y_autofocus -->
        <input
          id="pw"
          type="password"
          autocomplete="current-password"
          bind:value={password}
          autofocus
        />
      </div>

      {#if mode === "create"}
        <div class="field">
          <label class="field-label" for="pw2">Confirmation</label>
          <input id="pw2" type="password" autocomplete="new-password" bind:value={confirm} />
        </div>
      {/if}

      <div class="actions">
        <button
          type="button"
          class="btn text"
          onclick={() => {
            mode = "choose";
            error = "";
            password = "";
            confirm = "";
          }}
        >
          ← Retour
        </button>
        <button class="btn filled" type="submit" disabled={busy}>
          {busy ? "…" : mode === "create" ? "Créer et ouvrir" : "Déverrouiller"}
        </button>
      </div>
    </form>
  {/if}
</main>

<style>
  .lock {
    min-height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-6);
  }

  .scheme-slot {
    position: absolute;
    top: 1rem;
    right: 1rem;
  }

  .card {
    width: min(440px, 92vw);
    padding: var(--space-8) var(--space-6);
    text-align: center;
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-3);
  }

  .mark {
    width: 56px;
    height: 56px;
    margin-bottom: var(--space-4);
  }

  .mark-dark {
    display: none;
  }

  :global([data-mode="dark"]) .mark-light {
    display: none;
  }

  :global([data-mode="dark"]) .mark-dark {
    display: inline-block;
  }

  h1 {
    margin: 0 0 var(--space-2);
    font-family: var(--font-display);
    font-size: 2.1rem;
    font-weight: 400;
    letter-spacing: 0.01em;
  }

  .form-title {
    font-size: 1.6rem;
  }

  .tagline {
    margin: 0 0 var(--space-6);
    font-size: 0.9rem;
  }

  .filename {
    font-size: 0.78rem;
    word-break: break-all;
    margin: 0 0 var(--space-5);
  }

  .error-banner {
    margin-bottom: var(--space-4);
    text-align: left;
  }

  .actions {
    display: flex;
    gap: var(--space-3);
    justify-content: center;
    margin-top: var(--space-5);
  }

  .field {
    text-align: left;
  }
</style>
