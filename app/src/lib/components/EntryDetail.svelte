<script lang="ts">
  import { onDestroy } from "svelte";
  import type { EntryDetails, TotpStatus } from "#lib/types.ts";
  import * as api from "#lib/api.ts";
  import { errorMessage } from "#lib/errors.ts";
  import { copyWithAutoClear } from "#lib/clipboard.ts";
  import {
    domainFromUrl,
    initials,
    relativeDate,
    safeHttpUrl,
    toneFor,
  } from "#lib/format.ts";
  import Icon from "./Icon.svelte";

  let {
    details,
    review = null,
    onedit,
    ondelete,
    onback,
    onfavorite,
    onduplicate = () => {},
    ongenerate = () => {},
    onrestorehistory,
    onattachmentadd,
    onattachmentexport,
    onattachmentremove,
  }: {
    details: EntryDetails;
    review?: { title: string; text: string } | null;
    onedit: () => void;
    ondelete: () => void;
    onback?: () => void;
    onfavorite: () => void;
    onduplicate?: () => void;
    ongenerate?: () => void;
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
  let menuOpen = $state(false);
  let moreButton = $state<HTMLButtonElement | null>(null);
  let menuEl = $state<HTMLDivElement | null>(null);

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
          totpError = errorMessage(e);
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

  const initial = $derived(initials(details.info.title));
  const domain = $derived(domainFromUrl(details.info.url));
  const href = $derived(safeHttpUrl(details.info.url));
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

  function handleWindowClick(event: MouseEvent) {
    if (!menuOpen) return;
    const target = event.target as Node | null;
    if (menuEl?.contains(target) || moreButton?.contains(target)) return;
    menuOpen = false;
  }
</script>

<svelte:window onclick={handleWindowClick} />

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
          class:icon-btn--active={details.info.favorite}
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
          <Icon
            name={details.info.favorite ? "star" : "star_border"}
            fill={details.info.favorite}
            class="icon--sm"
          />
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
        <div class="menu-wrap">
          <button
            bind:this={moreButton}
            class="icon-btn"
            type="button"
            aria-haspopup="menu"
            aria-expanded={menuOpen}
            aria-label="Plus d’options"
            title="Plus d’options"
            onclick={() => (menuOpen = !menuOpen)}
          >
            <Icon name="more_horiz" class="icon--sm" />
          </button>
          {#if menuOpen}
            <div class="menu" role="menu" bind:this={menuEl}>
              <button
                class="menu__item"
                type="button"
                role="menuitem"
                onclick={() => {
                  menuOpen = false;
                  onedit();
                }}
              >
                <Icon name="edit" class="icon--sm" />Modifier
              </button>
              <button
                class="menu__item"
                type="button"
                role="menuitem"
                onclick={() => {
                  menuOpen = false;
                  onduplicate();
                }}
              >
                <Icon name="content_copy" class="icon--sm" />Dupliquer
              </button>
              <div class="menu__sep" role="separator"></div>
              <button
                class="menu__item menu__item--danger"
                type="button"
                role="menuitem"
                onclick={() => {
                  menuOpen = false;
                  ondelete();
                }}
              >
                <Icon name="delete" class="icon--sm" />Supprimer
              </button>
            </div>
          {/if}
        </div>
      </div>
    </div>

    <div class="detail-hero">
      <span class="detail-badge tone-{tone}" aria-hidden="true">{initial}</span>
      <div class="detail-hero__text">
        <h2 class="detail-title">{details.info.title || "(sans titre)"}</h2>
        {#if href}
          <a
            class="detail-domain"
            href={href}
            target="_blank"
            rel="noopener noreferrer"
            ><span>{domain || details.info.url}</span
            ><Icon name="open_in_new" class="icon--xs" /></a
          >
        {:else if domain}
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
      {#if details.otp}
        <span class="tag tag--ok"
          ><Icon name="shield" class="icon--xs" />TOTP activé</span
        >
      {:else}
        <span class="tag tag--warn"
          ><Icon name="gpp_maybe" class="icon--xs" />TOTP non configuré</span
        >
      {/if}
      {#if details.info.favorite}
        <span class="tag tag--violet"
          ><Icon name="star" fill class="icon--xs" />Favori</span
        >
      {/if}
    </div>

    <div class="detail-actions">
      <button
        class="btn btn--primary"
        type="button"
        disabled={!details.password}
        onclick={() => copy(details.password ?? "", "pw")}
      >
        <Icon name="content_copy" class="icon--sm" /><span class="action-label"
          >Copier le mot de passe</span
        >
      </button>
      <button
        class="btn btn--tonal"
        type="button"
        disabled={!details.info.username}
        onclick={() => copy(details.info.username ?? "", "user")}
      >
        <Icon name="person" class="icon--sm" /><span class="action-label"
          >Copier l’identifiant</span
        >
      </button>
      <button class="btn btn--outlined" type="button" onclick={onedit}>
        <Icon name="edit" class="icon--sm" />Modifier
      </button>
    </div>

    {#if review}
      <div class="review-alert" role="note">
        <Icon name="warning" class="icon--sm" />
        <div class="review-alert__text">
          <strong>{review.title}</strong>
          <p>{review.text}</p>
        </div>
        <button class="btn btn--sm" type="button" onclick={ongenerate}>
          <Icon name="auto_awesome" class="icon--sm" />Générer
        </button>
      </div>
    {/if}

    <section class="detail-section" aria-label="Identifiants">
      <h3 class="section-title">Identifiants</h3>
      <div class="cred-panel">
        <div class="cred-row">
          <span class="cred-row__label">Identifiant</span>
          <div class="cred-row__value">
            <span
              class="cred-row__text"
              class:mono={details.info.username}
              class:cred-none={!details.info.username}
              title={details.info.username ?? ""}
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
                ? (details.password ?? "")
                : "•".repeat(Math.min(details.password?.length ?? 0, 24)) ||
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
                onclick={() => (showPassword = !showPassword)}
              >
                <Icon
                  name={showPassword ? "visibility_off" : "visibility"}
                  class="icon--sm"
                />
              </button>
              <button
                class="icon-btn"
                type="button"
                title={copied === "pw"
                  ? "Copié !"
                  : "Copier le mot de passe"}
                aria-label="Copier le mot de passe"
                disabled={!details.password}
                onclick={() => copy(details.password ?? "", "pw")}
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
                        name={revealedFields[field.name]
                          ? "visibility_off"
                          : "visibility"}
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
                      name={copied === "custom" ? "check" : "content_copy"}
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
        <div class="cred-panel">
          {#if totpError}
            <div class="cred-row">
              <span class="cred-row__label">Code</span>
              <div class="cred-row__value">
                <span class="cred-row__text cred-none">{totpError}</span>
              </div>
            </div>
          {:else if totp}
            <div class="cred-row">
              <span class="cred-row__label">Libellé</span>
              <div class="cred-row__value">
                <span class="cred-row__text">{totp.label}</span>
              </div>
            </div>
            <div class="cred-row">
              <span class="cred-row__label">Code</span>
              <div class="cred-row__value">
                <span class="cred-row__text mono totp-code"
                  >{totp.code.slice(0, Math.ceil(totp.digits / 2))}&thinsp;{totp.code.slice(
                    Math.ceil(totp.digits / 2),
                  )}</span
                >
                <div class="cred-row__actions">
                  <button
                    class="icon-btn"
                    type="button"
                    title="Copier le code TOTP"
                    aria-label="Copier le code TOTP"
                    onclick={() => copy(totp?.code ?? "", "otp")}
                  >
                    <Icon
                      name={copied === "otp" ? "check" : "content_copy"}
                      class="icon--sm"
                    />
                  </button>
                </div>
              </div>
            </div>
            <div class="cred-row">
              <span class="cred-row__label">Valide encore</span>
              <div class="cred-row__value">
                <progress
                  class="totp-progress"
                  max={totp.period}
                  value={totp.valid_for}
                  aria-label="Temps restant avant le prochain code"
                ></progress>
                <span class="cred-row__text mono">{totp.valid_for} s</span>
              </div>
            </div>
          {:else}
            <div class="cred-row">
              <span class="cred-row__label">Code</span>
              <div class="cred-row__value">
                <span class="cred-row__text cred-none">Calcul du code…</span>
              </div>
            </div>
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
        <div class="meta-grid">
          <div class="meta-item">
            <span class="meta-label">TOTP</span>
            <span
              class="meta-value {details.otp
                ? 'meta-value--ok'
                : 'meta-value--warn'}"
            >
              <Icon
                name={details.otp ? "check_circle" : "gpp_maybe"}
                class="icon--xs"
              />{details.otp ? "Activé" : "Non configuré"}
            </span>
          </div>
          <div class="meta-item">
            <span class="meta-label">Dernière modification</span>
            <span class="meta-value">
              <Icon name="schedule" class="icon--xs" />{relativeDate(
                details.info.last_modified,
              )}
            </span>
          </div>
          <div class="meta-item">
            <span class="meta-label">Pièces jointes</span>
            <span class="meta-value">
              <Icon name="attach_file" class="icon--xs" />{details.attachments
                .length}
            </span>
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
          <Icon name="attach_file" class="icon--sm" />Ajouter
        </button>
      </div>
      {#if details.attachments.length === 0}
        <p class="notes-text cred-none">Aucune pièce jointe.</p>
      {:else}
        <div class="cred-panel">
          {#each details.attachments as attachment (attachment.name)}
            <div class="cred-row">
              <span class="cred-row__label" title={attachment.name}
                >{attachment.name}</span
              >
              <div class="cred-row__value">
                <span class="cred-row__text"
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
                    <Icon name="delete" class="icon--sm" />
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
        <div class="cred-panel">
          {#each details.history as item (item.index)}
            <div class="cred-row">
              <span class="cred-row__label" title={item.title}
                >{item.title || "(sans titre)"}</span
              >
              <div class="cred-row__value">
                <span class="cred-row__text"
                  >{item.username || "Identifiant non renseigné"}{item.tags.length >
                  0
                    ? ` · ${item.tags.map((tag) => `#${tag}`).join(" ")}`
                    : ""}</span
                >
                <div class="cred-row__actions">
                  <button
                    class="btn btn--outlined btn--sm"
                    type="button"
                    onclick={() => onrestorehistory(item.index)}
                  >
                    <Icon name="history" class="icon--sm" />Restaurer
                  </button>
                </div>
              </div>
            </div>
          {/each}
        </div>
      </section>
    {/if}
  </div>

  {#if copied}
    <div class="toast" role="status">
      <Icon name="check_circle" class="icon--sm" />
      <span class="toast__message">{copiedText}</span>
      <button class="toast__action" type="button" onclick={() => (copied = "")}>
        Fermer
      </button>
    </div>
  {/if}
</section>

<style>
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

  .totp-progress {
    flex: 1;
    height: 6px;
    accent-color: var(--md-sys-color-primary);
  }

  .totp-code {
    font-size: 18px;
    font-weight: 700;
    letter-spacing: 0.08em;
  }
</style>
