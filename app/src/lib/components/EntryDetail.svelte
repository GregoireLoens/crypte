<script lang="ts">
  import { onDestroy } from "svelte";
  import type { EntryDetails, TotpStatus } from "#lib/types.ts";
  import * as api from "#lib/api.ts";
  import { errorMessage } from "#lib/errors.ts";
  import { describePasswordStrength } from "#lib/password.ts";
  import { copyWithAutoClear } from "#lib/clipboard.ts";
  import {
    domainFromUrl,
    initials,
    safeHttpUrl,
    toneFor,
  } from "#lib/format.ts";
  import Icon from "./Icon.svelte";
  import Header from "./entry-detail/Header.svelte";
  import Credentials from "./entry-detail/Credentials.svelte";
  import CustomFields from "./entry-detail/CustomFields.svelte";
  import Totp from "./entry-detail/Totp.svelte";
  import Security from "./entry-detail/Security.svelte";
  import Attachments from "./entry-detail/Attachments.svelte";
  import History from "./entry-detail/History.svelte";
  import { formatCopiedMessage } from "./entry-detail/format.ts";
  import type {
    CopiedState,
    CopyTarget,
    PasswordStrengthView,
  } from "./entry-detail/types.ts";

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
  let copied = $state<CopiedState>("");
  let copyTimer: ReturnType<typeof setTimeout> | null = null;
  let revealedFields = $state<Record<string, boolean>>({});
  let totp = $state<TotpStatus | null>(null);
  let totpError = $state("");
  let menuOpen = $state(false);
  let strength = $state<PasswordStrengthView | null>(null);
  let strengthError = $state("");
  let strengthRequest = 0;
  let destroyed = false;

  onDestroy(() => {
    destroyed = true;
    strengthRequest += 1;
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

  // Seul le résultat du cœur alimente la carte de robustesse. L'identifiant de
  // requête et le drapeau de destruction ignorent les réponses tardives.
  $effect(() => {
    const password = details.password;
    // Recalcule aussi lorsqu'on change d'entrée avec le même mot de passe.
    void details.info.uuid;
    const request = ++strengthRequest;
    strength = null;
    strengthError = "";
    if (!password) return;

    const evaluate = async () => {
      try {
        const result = await api.passwordStrength(password);
        if (destroyed || request !== strengthRequest) return;
        strength = {
          ...result,
          ...describePasswordStrength(result.score),
          length: Array.from(password).length,
        };
      } catch (e) {
        if (destroyed || request !== strengthRequest) return;
        strength = null;
        strengthError = errorMessage(e);
      }
    };
    void evaluate();

    return () => {
      if (request === strengthRequest) strengthRequest += 1;
    };
  });

  const copiedText = $derived(formatCopiedMessage(copied));

  async function copy(value: string, what: CopyTarget) {
    if (!value) return;
    await copyWithAutoClear(value);
    copied = what;
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => (copied = ""), 4000);
  }

  function togglePassword() {
    showPassword = !showPassword;
  }

  function toggleFieldReveal(name: string) {
    revealedFields = {
      ...revealedFields,
      [name]: !revealedFields[name],
    };
  }

  function toggleMenu() {
    menuOpen = !menuOpen;
  }

  function closeMenu() {
    menuOpen = false;
  }
</script>

<section class="detail-sheet">
  <Header
    {details}
    {review}
    {initial}
    {domain}
    {href}
    {tone}
    {menuOpen}
    {onback}
    {onedit}
    {ondelete}
    {onfavorite}
    {onduplicate}
    {ongenerate}
    oncopy={copy}
    onmenutoggle={toggleMenu}
    onmenuclose={closeMenu}
  >
    <Credentials
      username={details.info.username}
      password={details.password}
      url={details.info.url}
      {href}
      {showPassword}
      {copied}
      oncopy={copy}
      ontogglepassword={togglePassword}
    />

    {#if details.custom_fields.length > 0}
      <CustomFields
        fields={details.custom_fields}
        {revealedFields}
        {copied}
        oncopy={copy}
        ontogglefield={toggleFieldReveal}
      />
    {/if}

    {#if details.otp}
      <Totp {totp} {totpError} {copied} oncopy={copy} />
    {/if}

    <Security {details} {strength} error={strengthError} />

    <section class="detail-section" aria-label="Notes">
      <h3 class="section-title">Notes</h3>
      {#if details.notes}
        <p class="notes-text">{details.notes}</p>
      {:else}
        <p class="notes-text cred-none">Aucune note pour cette entrée.</p>
      {/if}
    </section>

    <Attachments
      attachments={details.attachments}
      {onattachmentadd}
      {onattachmentexport}
      {onattachmentremove}
    />

    {#if details.history.length > 0}
      <History history={details.history} {onrestorehistory} />
    {/if}
  </Header>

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
