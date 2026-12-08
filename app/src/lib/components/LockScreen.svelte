<script lang="ts">
  import { open as openDialog, save } from "@tauri-apps/plugin-dialog";
  import * as api from "$lib/api";
  import { toggleTheme } from "$lib/theme";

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

<main class="lock">
  <button class="ghost theme-toggle" onclick={toggleTheme} title="Thème">◐</button>

  {#if mode === "choose"}
    <div class="panel card">
      <h1>🔐 Crypte</h1>
      <p class="muted">Gestionnaire de mots de passe local, compatible KeePass.</p>
      <div class="actions">
        <button class="primary" onclick={pickExisting}>Ouvrir un coffre…</button>
        <button onclick={pickNew}>Créer un coffre…</button>
      </div>
    </div>
  {:else}
    <form class="panel card" onsubmit={submit}>
      <h1>{mode === "create" ? "Nouveau coffre" : "Coffre verrouillé"}</h1>
      <p class="muted filename" title={path}>{path}</p>

      {#if error}<div class="error-banner">{error}</div>{/if}

      <div class="field">
        <label for="pw">Mot de passe maître</label>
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
          <label for="pw2">Confirmation</label>
          <input id="pw2" type="password" autocomplete="new-password" bind:value={confirm} />
        </div>
      {/if}

      <div class="actions">
        <button
          type="button"
          class="ghost"
          onclick={() => {
            mode = "choose";
            error = "";
            password = "";
            confirm = "";
          }}
        >
          ← Retour
        </button>
        <button class="primary" type="submit" disabled={busy}>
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
    position: relative;
  }

  .theme-toggle {
    position: absolute;
    top: 1rem;
    right: 1rem;
    font-size: 1.2rem;
  }

  .card {
    width: min(420px, 92vw);
    padding: 2rem;
    text-align: center;
    box-shadow: var(--shadow);
  }

  h1 {
    margin: 0 0 0.5rem;
    font-size: 1.5rem;
  }

  .filename {
    font-size: 0.85rem;
    word-break: break-all;
    margin-bottom: 1.2rem;
  }

  .actions {
    display: flex;
    gap: 0.6rem;
    justify-content: center;
    margin-top: 1.2rem;
  }

  .field {
    text-align: left;
  }
</style>