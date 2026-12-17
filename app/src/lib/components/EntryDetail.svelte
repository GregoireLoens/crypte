<script lang="ts">
  import { onDestroy } from "svelte";
  import type { EntryDetails, TotpStatus } from "$lib/types";
  import * as api from "$lib/api";
  import { copyWithAutoClear } from "$lib/clipboard";
  import { domainFromUrl, initials, toneFor } from "$lib/format";
  import Icon from "./Icon.svelte";

  let {
    details,
    onedit,
    ondelete,
    onback,
    onfavorite,
    onrestorehistory,
    onattachmentadd,
    onattachmentexport,
    onattachmentremove,
  }: {
    details: EntryDetails;
    onedit: () => void;
    ondelete: () => void;
    onback?: () => void;
    onfavorite: () => void;
    onrestorehistory: (index: number) => void;
    onattachmentadd: () => void;
    onattachmentexport: (name: string) => void;
    onattachmentremove: (name: string) => void;
  } = $props();

  let showPassword = $state(false);
  let copied = $state("");
  let copyTimer: ReturnType<typeof setTimeout> | null = null;
  let revealedFields = $state<Record<string, boolean>>({});
  let totp = $state<TotpStatus | null>(null);
  let totpError = $state("");

  onDestroy(() => {
    if (copyTimer) clearTimeout(copyTimer);
  });

  // Récupère le code TOTP courant et le rafraîchit chaque seconde.
  $effect(() => {
    const hasOtp = Boolean(details.otp);
    const uuid = details.info.uuid;
    if (!hasOtp) {
      totp = null;
      totpError = "";
      return;
    }
    totp = null;
    totpError = "";
    let cancelled = false;
    const refresh = async () => {
      try {
        const status = await api.entryTotp(uuid);
        if (!cancelled) {
          totp = status;
          totpError = "";
        }
      } catch (e) {
        if (!cancelled) {
          totp = null;
          totpError = String(e);
        }
      }
    };
    refresh();
    const interval = setInterval(refresh, 1000);
    return () => {
      cancelled = true;
      clearInterval(interval);
    };
  });

  function toggleFieldReveal(name: string) {
    revealedFields = {
      ...revealedFields,
      [name]: !revealedFields[name],
    };
  }

  function fieldValue(field: { value: string; protected: boolean; name: string }) {
    if (field.protected && !revealedFields[field.name]) {
      return "•".repeat(Math.min(field.value.length, 24)) || "—";
    }
    return field.value || "—";
  }

  function formatBytes(size: number) {
    if (size < 1024) return `${size} o`;
    if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} Ko`;
    return `${(size / (1024 * 1024)).toFixed(1)} Mio`;
  }

  const initial = $derived(initials(details.info.title));
  const domain = $derived(domainFromUrl(details.info.url));
  const tone = $derived(toneFor(details.info.uuid || details.info.title));

  // Estimation de force : longueur + diversité des classes (barème 1 à 4).
  const strength = $derived.by(() => {
    const pw = details.password ?? "";
    if (!pw) return null;
    let score = 0;
    if (pw.length >= 8) score += 1;
    if (pw.length >= 12) score += 1;
    if (pw.length >= 16) score += 1;
    const classes = [/[a-z]/, /[A-Z]/, /\d/, /[^A-Za-z0-9]/].filter((re) =>
      re.test(pw),
    ).length;
    if (classes >= 3) score += 1;
    const value = Math.max(1, Math.min(4, score));
    if (value >= 4)
      return { score: value, label: "Fort", tone: "ok", icon: "shield-check", length: pw.length };
    if (value === 3)
      return { score: value, label: "Solide", tone: "ok", icon: "check-circle", length: pw.length };
    if (value === 2)
      return { score: value, label: "Moyen", tone: "warn", icon: "alert", length: pw.length };
    return { score: value, label: "Faible", tone: "danger", icon: "alert", length: pw.length };
  });

  const copiedText = $derived(
    copied === "pw"
      ? "Mot de passe copié dans le presse-papiers."
      : copied === "user"
        ? "Identifiant copié dans le presse-papiers."
        : copied === "url"
          ? "URL copiée dans le presse-papiers."
          : copied === "otp"
            ? "Code TOTP copié dans le presse-papiers."
            : copied === "custom"
              ? "Valeur du champ copiée dans le presse-papiers."
              : "",
  );

  async function copy(value: string, what: string) {
    if (!value) return;
    await copyWithAutoClear(value);
    copied = what;
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => (copied = ""), 4000);
  }
</script>

<section class="detail-sheet">
  <div class="detail-mobilebar">
    <button
      class="icon-btn"
      type="button"
      title="Retour à la liste"
      aria-label="Retour à la liste"
      onclick={onback}
    >
      <Icon name="arrow-left" />
    </button>
    <span class="detail-mobilebar__title">Détail de l’entrée</span>
    <button
      class="icon-btn"
      type="button"
      title="Modifier l’entrée"
      aria-label="Modifier l’entrée"
      onclick={onedit}
    >
      <Icon name="edit" class="icon--sm" />
    </button>
  </div>

  <div class="detail-content">
    <div class="detail-toolbar">
      <span class="detail-toolbar__label">Détail de l’entrée</span>
      <div class="detail-toolbar__actions">
        <button
          class="icon-btn"
          class:icon-btn--tonal={details.info.favorite}
          type="button"
          title={details.info.favorite
            ? "Retirer des favoris"
            : "Ajouter aux favoris"}
          aria-label={details.info.favorite
            ? "Retirer des favoris"
            : "Ajouter aux favoris"}
          aria-pressed={details.info.favorite}
          onclick={onfavorite}
        >
          <Icon name="star" fill={details.info.favorite} class="icon--sm" />
        </button>
        <button
          class="icon-btn"
          type="button"
          title="Modifier l’entrée"
          aria-label="Modifier l’entrée"
          onclick={onedit}
        >
          <Icon name="edit" class="icon--sm" />
        </button>
        <button
          class="icon-btn danger"
          type="button"
          title="Supprimer l’entrée"
          aria-label="Supprimer l’entrée"
          onclick={ondelete}
        >
          <Icon name="trash" class="icon--sm" />
        </button>
      </div>
    </div>

    <div class="detail-hero">
      <span class="detail-badge tone-{tone}" aria-hidden="true">{initial}</span>
      <div class="detail-hero__text">
        <h2 class="detail-title">{details.info.title || "(sans titre)"}</h2>
        {#if domain}
          <span class="detail-domain">{domain}</span>
        {/if}
      </div>
    </div>

    <div class="detail-tags">
      {#if details.info.group}
        <span class="tag">
          <Icon name="folder" class="icon--xs" />{details.info.group}
        </span>
      {:else}
        <span class="tag"><Icon name="folder" class="icon--xs" />Racine</span>
      {/if}
      {#each details.info.tags as tag (tag)}
        <span class="tag">#{tag}</span>
      {/each}
      {#if details.info.favorite}
        <span class="tag"><Icon name="star" fill class="icon--xs" />Favori</span>
      {/if}
    </div>

    <div class="detail-actions">
      <button
        class="btn btn--primary"
        type="button"
        disabled={!details.password}
        onclick={() => copy(details.password ?? "", "pw")}
      >
        <Icon name="copy" class="icon--sm" /><span class="action-label"
          >Copier le mot de passe</span
        >
      </button>
      {#if details.info.username}
        <button
          class="btn btn--tonal"
          type="button"
          onclick={() => copy(details.info.username ?? "", "user")}
        >
          <Icon name="person" class="icon--sm" /><span class="action-label"
            >Copier l’identifiant</span
          >
        </button>
      {/if}
      <button class="btn btn--outlined" type="button" onclick={onedit}>
        <Icon name="edit" class="icon--sm" />Modifier
      </button>
    </div>

    <section class="detail-section" aria-label="Identifiants">
      <h3 class="section-title">Identifiants</h3>
      <div class="cred-panel">
        <div class="cred-row">
          <span class="cred-row__label">Identifiant</span>
          <div class="cred-row__value">
            <span class="cred-row__text mono" title={details.info.username ?? ""}
              >{details.info.username || "Non renseigné"}</span
            >
            <div class="cred-row__actions">
              <button
                class="icon-btn"
                type="button"
                aria-label="Copier l’identifiant"
                title={copied === "user" ? "Copié !" : "Copier l’identifiant"}
                disabled={!details.info.username}
                onclick={() => copy(details.info.username ?? "", "user")}
              >
                <Icon name={copied === "user" ? "check" : "copy"} class="icon--sm" />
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
                ? (details.password ?? "")
                : "•".repeat(Math.min(details.password?.length ?? 0, 24)) || "Non renseigné"}</span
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
                onclick={() => (showPassword = !showPassword)}
              >
                <Icon
                  name={showPassword ? "eye-off" : "eye"}
                  class="icon--sm"
                />
              </button>
              <button
                class="icon-btn"
                type="button"
                title={copied === "pw"
                  ? "Copié ! (effacement auto 20 s)"
                  : "Copier le mot de passe"}
                aria-label="Copier le mot de passe"
                disabled={!details.password}
                onclick={() => copy(details.password ?? "", "pw")}
              >
                <Icon name={copied === "pw" ? "check" : "copy"} class="icon--sm" />
              </button>
            </div>
          </div>
        </div>

        <div class="cred-row">
          <span class="cred-row__label">Site web</span>
          <div class="cred-row__value">
            {#if details.info.url}
              <span class="cred-row__text cred-link" title={details.info.url}
                >{details.info.url}</span
              >
              <div class="cred-row__actions">
                <button
                  class="icon-btn"
                  type="button"
                  title={copied === "url" ? "Copié !" : "Copier l’URL"}
                  aria-label="Copier l’URL"
                  onclick={() => copy(details.info.url ?? "", "url")}
                >
                  <Icon name={copied === "url" ? "check" : "copy"} class="icon--sm" />
                </button>
              </div>
            {:else}
              <span class="cred-row__text cred-none">Aucun site renseigné</span>
            {/if}
          </div>
        </div>
      </div>
    </section>

    {#if details.custom_fields.length > 0}
      <section class="detail-section" aria-label="Champs personnalisés">
        <h3 class="section-title">Champs personnalisés</h3>
        <div class="cred-panel">
          {#each details.custom_fields as field (field.name)}
            <div class="cred-row">
              <span class="cred-row__label" title={field.name}>{field.name}</span>
              <div class="cred-row__value">
                <span
                  class="cred-row__text"
                  class:mono={!field.protected || revealedFields[field.name]}
                  class:cred-row__text--secret={field.protected}
                  class:is-revealed={!field.protected ||
                    revealedFields[field.name]}
                  title={field.protected && !revealedFields[field.name]
                    ? "Valeur protégée"
                    : field.value}>{fieldValue(field)}</span
                >
                <div class="cred-row__actions">
                  {#if field.protected}
                    <button
                      class="icon-btn"
                      type="button"
                      title={revealedFields[field.name]
                        ? "Masquer la valeur"
                        : "Afficher la valeur"}
                      aria-label={revealedFields[field.name]
                        ? "Masquer la valeur"
                        : "Afficher la valeur"}
                      aria-pressed={Boolean(revealedFields[field.name])}
                      onclick={() => toggleFieldReveal(field.name)}
                    >
                      <Icon
                        name={revealedFields[field.name] ? "eye-off" : "eye"}
                        class="icon--sm"
                      />
                    </button>
                  {/if}
                  <button
                    class="icon-btn"
                    type="button"
                    title="Copier la valeur"
                    aria-label="Copier la valeur du champ"
                    disabled={!field.value}
                    onclick={() => copy(field.value, "custom")}
                  >
                    <Icon
                      name={copied === "custom" ? "check" : "copy"}
                      class="icon--sm"
                    />
                  </button>
                </div>
              </div>
            </div>
          {/each}
        </div>
      </section>
    {/if}

    {#if details.otp}
      <section class="detail-section" aria-label="Code à usage unique">
        <h3 class="section-title">TOTP</h3>
        <div class="totp-panel">
          {#if totpError}
            <p class="cred-none">{totpError}</p>
          {:else if totp}
            <div class="totp-head">
              <div class="totp-identity">
                <strong>{totp.issuer || "Code à usage unique"}</strong>
                <span>{totp.label}</span>
              </div>
              <button
                class="icon-btn"
                type="button"
                title="Copier le code TOTP"
                aria-label="Copier le code TOTP"
                onclick={() => copy(totp?.code ?? "", "otp")}
              >
                <Icon
                  name={copied === "otp" ? "check" : "copy"}
                  class="icon--sm"
                />
              </button>
            </div>
            <code class="totp-code"
              >{totp.code.slice(0, Math.ceil(totp.digits / 2))}&thinsp;{totp.code.slice(
                Math.ceil(totp.digits / 2),
              )}</code
            >
            <div class="totp-meta">
              <progress
                max={totp.period}
                value={totp.valid_for}
                aria-label="Temps restant avant le prochain code"
              ></progress>
              <span>{totp.valid_for} s</span>
            </div>
          {:else}
            <p class="cred-none">Calcul du code…</p>
          {/if}
        </div>
      </section>
    {/if}

    {#if strength}
      <section class="detail-section" aria-label="Sécurité">
        <h3 class="section-title">Sécurité</h3>
        <div class="strength strength--{strength.tone}">
          <div class="strength__head">
            <span class="strength__label">
              <Icon name={strength.icon} class="icon--sm" />{strength.label}
            </span>
            <span class="strength__meta">{strength.length} caractères</span>
          </div>
          <div
            class="strength__bars"
            role="img"
            aria-label="Robustesse du mot de passe : {strength.label}, {strength.score} sur 4"
          >
            {#each [1, 2, 3, 4] as value (value)}
              <span class:is-on={value <= strength.score}></span>
            {/each}
          </div>
        </div>
      </section>
    {/if}

    <section class="detail-section" aria-label="Notes">
      <h3 class="section-title">Notes</h3>
      {#if details.notes}
        <p class="notes-text">{details.notes}</p>
      {:else}
        <p class="notes-text cred-none">Aucune note pour cette entrée.</p>
      {/if}
    </section>

    <section class="detail-section" aria-label="Pièces jointes">
      <div class="section-head">
        <h3 class="section-title">Pièces jointes</h3>
        <button
          class="btn btn--outlined btn--sm"
          type="button"
          onclick={onattachmentadd}
        >
          <Icon name="attachment" class="icon--sm" />Ajouter
        </button>
      </div>
      {#if details.attachments.length === 0}
        <p class="notes-text cred-none">Aucune pièce jointe.</p>
      {:else}
        <div class="cred-panel">
          {#each details.attachments as attachment (attachment.name)}
            <div class="cred-row">
              <span class="cred-row__label attach-name" title={attachment.name}
                ><Icon name="attachment" class="icon--xs" />{attachment.name}</span
              >
              <div class="cred-row__value">
                <span class="cred-row__text muted"
                  >{formatBytes(attachment.size)}{attachment.protected
                    ? " · protégé"
                    : ""}</span
                >
                <div class="cred-row__actions">
                  <button
                    class="icon-btn"
                    type="button"
                    title="Exporter la pièce jointe"
                    aria-label="Exporter la pièce jointe"
                    onclick={() => onattachmentexport(attachment.name)}
                  >
                    <Icon name="download" class="icon--sm" />
                  </button>
                  <button
                    class="icon-btn danger"
                    type="button"
                    title="Supprimer la pièce jointe"
                    aria-label="Supprimer la pièce jointe"
                    onclick={() => onattachmentremove(attachment.name)}
                  >
                    <Icon name="trash" class="icon--sm" />
                  </button>
                </div>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </section>

    {#if details.history.length > 0}
      <section class="detail-section" aria-label="Historique">
        <h3 class="section-title">Historique ({details.history.length})</h3>
        <div class="history-list">
          {#each details.history as item (item.index)}
            <div class="history-row">
              <div class="history-main">
                <strong>{item.title || "(sans titre)"}</strong>
                <span
                  >{item.username || "Identifiant non renseigné"}{item.tags.length >
                  0
                    ? ` · ${item.tags.map((tag) => `#${tag}`).join(" ")}`
                    : ""}</span
                >
              </div>
              <button
                class="btn btn--outlined btn--sm"
                type="button"
                onclick={() => onrestorehistory(item.index)}
              >
                <Icon name="history" class="icon--sm" />Restaurer
              </button>
            </div>
          {/each}
        </div>
      </section>
    {/if}
  </div>

  {#if copied}
    <div class="toast" role="status">
      <Icon name="check-circle" class="icon--sm" />
      <span class="toast__message">{copiedText}</span>
      <button class="toast__action" type="button" onclick={() => (copied = "")}>
        Fermer
      </button>
    </div>
  {/if}
</section>

<style>
  .detail-sheet {
    position: relative;
    width: 100%;
    height: 100%;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 22px clamp(22px, 3.2vw, 40px) 48px;
    scrollbar-width: thin;
    scrollbar-color: var(--app-border) transparent;
  }

  .detail-content {
    width: 100%;
    max-width: 780px;
    margin: 0 auto;
  }

  .detail-mobilebar {
    display: none;
    align-items: center;
    gap: 6px;
    min-height: 52px;
    margin: -8px -8px 8px;
  }

  .detail-mobilebar__title {
    flex: 1;
    font-size: 14px;
    font-weight: 650;
  }

  .detail-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 44px;
    margin-bottom: 16px;
  }

  .detail-toolbar__label {
    color: var(--on-surface-variant);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.09em;
    text-transform: uppercase;
  }

  .detail-toolbar__actions {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .detail-toolbar__actions .danger:hover {
    background: var(--md-sys-color-error-container);
    color: var(--on-error-container);
  }

  .detail-hero {
    display: flex;
    align-items: center;
    gap: 16px;
    margin-bottom: 20px;
  }

  .detail-badge {
    display: inline-grid;
    width: 62px;
    height: 62px;
    flex: none;
    place-items: center;
    border-radius: 19px;
    font-size: 21px;
    font-weight: 800;
    letter-spacing: -0.02em;
    line-height: 1;
    box-shadow:
      0 0 0 3px var(--app-card),
      0 0 0 4px var(--app-border-soft);
  }

  .detail-hero__text {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .detail-title {
    overflow-wrap: anywhere;
    font-size: clamp(25px, 2.5vw, 32px);
    font-weight: 700;
    letter-spacing: -0.035em;
    line-height: 1.1;
  }

  .detail-domain {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    width: fit-content;
    max-width: 100%;
    overflow: hidden;
    color: var(--md-sys-color-primary);
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .detail-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 20px;
  }

  .tag {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-height: 28px;
    padding: 0 10px;
    border-radius: 999px;
    background: var(--surface-container-high);
    color: var(--on-surface-variant);
    font-size: 11.5px;
    font-weight: 650;
    line-height: 1;
    white-space: nowrap;
  }

  .detail-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 24px;
  }

  .detail-section {
    margin-top: 26px;
  }

  .section-title {
    margin-bottom: 10px;
    color: var(--on-surface-variant);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.09em;
    text-transform: uppercase;
  }

  .cred-panel {
    overflow: hidden;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-lg);
    background: var(--app-card);
    box-shadow: 0 1px 2px rgb(10 42 99 / 0.04);
  }

  .cred-row {
    display: grid;
    grid-template-columns: 138px minmax(0, 1fr);
    align-items: center;
    gap: 12px;
    min-height: 58px;
    padding: 10px 16px;
    border-bottom: 1px solid var(--app-border-soft);
  }

  .cred-row:last-child {
    border-bottom: 0;
  }

  .cred-row__label {
    color: var(--on-surface-variant);
    font-size: 12px;
    font-weight: 600;
  }

  .cred-row__value {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .cred-row__text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    font-size: 13px;
    line-height: 1.5;
  }

  .cred-row__text.mono {
    font-size: 12.5px;
  }

  .cred-row__text--secret {
    font-family: var(--font-mono);
    font-size: 13.5px;
    letter-spacing: 0.04em;
  }

  .cred-row__text--secret.is-revealed {
    letter-spacing: 0;
  }

  .cred-link {
    overflow: hidden;
    color: var(--md-sys-color-primary);
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cred-none {
    color: var(--on-surface-variant);
    font-style: italic;
  }

  .cred-row__actions {
    display: flex;
    align-items: center;
    gap: 2px;
    flex: none;
  }

  .cred-row__actions .icon-btn {
    width: 38px;
    height: 38px;
    border-radius: 11px;
  }

  .cred-row__actions .icon-btn:disabled {
    opacity: 0.35;
  }

  .strength {
    padding: 16px;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-lg);
    background: var(--app-card);
  }

  .strength__head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 10px;
  }

  .strength__label {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 700;
  }

  .strength__meta {
    color: var(--on-surface-variant);
    font-family: var(--font-mono);
    font-size: 11.5px;
    white-space: nowrap;
  }

  .strength__bars {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 5px;
  }

  .strength__bars span {
    height: 6px;
    border-radius: 999px;
    background: var(--surface-container-high);
  }

  .strength__bars span.is-on {
    background: var(--strength-color, var(--md-sys-color-success));
  }

  .strength--ok {
    --strength-color: var(--md-sys-color-success);
  }

  .strength--warn {
    --strength-color: var(--md-sys-color-warning);
  }

  .strength--danger {
    --strength-color: var(--md-sys-color-error);
  }

  .notes-text {
    padding: 16px;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-lg);
    background: var(--app-card);
    color: var(--on-surface-variant);
    font-size: 13.5px;
    line-height: 1.65;
    overflow-wrap: anywhere;
    white-space: pre-line;
  }

  @media (max-width: 1080px) {
    .detail-mobilebar {
      display: flex;
    }

    .detail-toolbar {
      display: none;
    }
  }

  @media (max-width: 767px) {
    .detail-sheet {
      padding: 12px 16px 28px;
    }

    .detail-mobilebar {
      margin: 0 0 8px;
      min-height: 48px;
    }

    .detail-hero {
      gap: 14px;
      margin-bottom: 16px;
    }

    .detail-badge {
      width: 54px;
      height: 54px;
      border-radius: 17px;
      font-size: 18px;
    }

    .detail-title {
      font-size: 27px;
    }

    .detail-actions {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 8px;
    }

    .detail-actions .btn {
      padding: 0 12px;
      font-size: 13px;
    }

    .detail-actions .btn--primary {
      grid-column: 1 / -1;
    }

    .cred-row {
      grid-template-columns: minmax(0, 1fr);
      gap: 4px;
      padding: 12px 14px;
    }

    .cred-row__value {
      width: 100%;
    }

    .cred-row__label {
      font-size: 11px;
    }
  }

  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 10px;
  }

  .section-head .section-title {
    margin-bottom: 0;
  }

  .totp-panel {
    display: grid;
    gap: 10px;
    padding: 16px;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-md);
    background: var(--surface-container-low);
  }

  .totp-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .totp-identity {
    display: grid;
    gap: 2px;
    min-width: 0;
  }

  .totp-identity strong {
    font-size: 13px;
    font-weight: 700;
  }

  .totp-identity span {
    overflow: hidden;
    color: var(--on-surface-variant);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .totp-code {
    font-family: var(--font-mono);
    font-size: 30px;
    font-weight: 700;
    letter-spacing: 0.08em;
    line-height: 1.2;
  }

  .totp-meta {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--on-surface-variant);
    font-size: 12px;
  }

  .totp-meta progress {
    flex: 1;
    height: 6px;
    accent-color: var(--md-sys-color-primary);
  }

  .attach-name {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .history-list {
    display: grid;
    gap: 8px;
  }

  .history-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 12px;
    border: 1px solid var(--app-border-soft);
    border-radius: var(--radius-md);
    background: var(--app-card);
  }

  .history-main {
    display: grid;
    gap: 2px;
    min-width: 0;
  }

  .history-main strong {
    overflow: hidden;
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .history-main span {
    overflow: hidden;
    color: var(--on-surface-variant);
    font-size: 11.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  @media (max-width: 420px) {
    .detail-actions .btn :global(.icon) {
      display: none;
    }
  }
</style>
