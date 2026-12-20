<script lang="ts">
  import Icon from "../Icon.svelte";
  import type { CopiedState, CopyHandler } from "./types.ts";

  let {
    username,
    password,
    url,
    href,
    showPassword,
    copied,
    oncopy,
    ontogglepassword,
  }: {
    username: string | null;
    password: string | null;
    url: string | null;
    href: string | null;
    showPassword: boolean;
    copied: CopiedState;
    oncopy: CopyHandler;
    ontogglepassword: () => void;
  } = $props();
</script>

<section class="detail-section" aria-label="Identifiants">
  <h3 class="section-title">Identifiants</h3>
  <div class="cred-panel">
    <div class="cred-row">
      <span class="cred-row__label">Identifiant</span>
      <div class="cred-row__value">
        <span
          class="cred-row__text"
          class:mono={username}
          class:cred-none={!username}
          title={username ?? ""}
          >{username || "Non renseigné"}</span
        >
        <div class="cred-row__actions">
          <button
            class="icon-btn"
            type="button"
            aria-label="Copier l’identifiant"
            title={copied === "user" ? "Copié !" : "Copier l’identifiant"}
            disabled={!username}
            onclick={() => oncopy(username ?? "", "user")}
          >
            <Icon
              name={copied === "user" ? "check" : "content_copy"}
              class="icon--sm"
            />
          </button>
        </div>
      </div>
    </div>

    <div class="cred-row">
      <span class="cred-row__label">Mot de passe</span>
      <div class="cred-row__value">
        <span
          class="cred-row__text cred-row__text--secret"
          class:is-revealed={showPassword}
          >{showPassword
            ? (password ?? "")
            : "•".repeat(Math.min(password?.length ?? 0, 24)) ||
              "Non renseigné"}</span
        >
        <div class="cred-row__actions">
          <button
            class="icon-btn"
            type="button"
            title={showPassword
              ? "Masquer le mot de passe"
              : "Afficher le mot de passe"}
            aria-label={showPassword
              ? "Masquer le mot de passe"
              : "Afficher le mot de passe"}
            aria-pressed={showPassword}
            onclick={ontogglepassword}
          >
            <Icon
              name={showPassword ? "visibility_off" : "visibility"}
              class="icon--sm"
            />
          </button>
          <button
            class="icon-btn"
            type="button"
            title={copied === "pw" ? "Copié !" : "Copier le mot de passe"}
            aria-label="Copier le mot de passe"
            disabled={!password}
            onclick={() => oncopy(password ?? "", "pw")}
          >
            <Icon
              name={copied === "pw" ? "check" : "content_copy"}
              class="icon--sm"
            />
          </button>
        </div>
      </div>
    </div>

    <div class="cred-row">
      <span class="cred-row__label">Site web</span>
      <div class="cred-row__value">
        {#if href}
          <span class="cred-row__text cred-link" title={url}>{url}</span>
          <div class="cred-row__actions">
            <button
              class="icon-btn"
              type="button"
              title={copied === "url" ? "Copié !" : "Copier l’URL"}
              aria-label="Copier l’URL"
              onclick={() => oncopy(url ?? "", "url")}
            >
              <Icon
                name={copied === "url" ? "check" : "content_copy"}
                class="icon--sm"
              />
            </button>
            <a
              class="icon-btn"
              href={href}
              target="_blank"
              rel="noopener noreferrer"
              title="Ouvrir le site"
              aria-label="Ouvrir le site dans un nouvel onglet"
            >
              <Icon name="open_in_new" class="icon--sm" />
            </a>
          </div>
        {:else}
          <span class="cred-row__text cred-none">Aucun site renseigné</span>
        {/if}
      </div>
    </div>
  </div>
</section>
