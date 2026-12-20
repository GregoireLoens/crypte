<script lang="ts">
  import Icon from "#lib/components/Icon.svelte";
  import ThemeToggle from "#lib/components/ThemeToggle.svelte";

  let {
    eyebrow,
    title,
    initials,
    vaultPath,
    onopenpalette,
    onnew,
    onbackup,
    onlock,
  }: {
    eyebrow: string;
    title: string;
    initials: string;
    vaultPath: string;
    onopenpalette: () => void;
    onnew: () => void;
    onbackup: () => void | Promise<void>;
    onlock: () => void | Promise<void>;
  } = $props();
</script>

<header class="topbar">
  <div class="topbar__left">
    <img
      class="topbar__brand"
      src="/logo/crypte-icon.svg"
      width="64"
      height="64"
      alt=""
    />
    <div class="topbar__title">
      <p class="topbar__eyebrow">{eyebrow}</p>
      <h1 class="topbar__heading" {title}>{title}</h1>
    </div>
  </div>
  <div class="topbar__actions">
    <button
      class="command-btn"
      type="button"
      aria-haspopup="dialog"
      onclick={onopenpalette}
    >
      <Icon name="search" class="icon--sm" />
      <span class="command-btn__label">Rechercher une entrée…</span>
      <kbd>Ctrl K</kbd>
    </button>
    <button
      class="btn btn--primary topbar__add"
      type="button"
      aria-label="Nouvelle entrée"
      title="Nouvelle entrée"
      onclick={onnew}
    >
      <Icon name="add" class="icon--sm" />
      <span class="topbar__add-label">Nouvelle entrée</span>
    </button>
    <ThemeToggle class="topbar__theme" />
    <button
      class="icon-btn topbar__backup"
      type="button"
      aria-label="Créer une sauvegarde .bak"
      title="Créer une sauvegarde .bak"
      onclick={onbackup}
    >
      <Icon name="backup" class="icon--sm" />
    </button>
    <button
      class="icon-btn topbar__lock"
      type="button"
      aria-label="Verrouiller le coffre"
      title="Verrouiller le coffre"
      onclick={onlock}
    >
      <Icon name="lock" class="icon--sm" />
    </button>
    <span class="avatar" title={vaultPath} aria-hidden="true">{initials}</span>
  </div>
</header>
