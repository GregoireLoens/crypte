<script lang="ts">
  import Icon from "../Icon.svelte";

  let {
    onOpen,
    onCreate,
  }: {
    onOpen: () => void | Promise<void>;
    onCreate: () => void | Promise<void>;
  } = $props();
</script>

<div class="lock-form">
  <span class="lock-form__icon" aria-hidden="true">
    <Icon name="lock" />
  </span>
  <p class="eyebrow">Coffre personnel</p>
  <h1 class="lock-form__title">Bienvenue dans Crypte</h1>
  <p class="lock-form__lede">
    Ouvrez un coffre <span class="mono">.kdbx</span> existant ou créez-en
    un nouveau. Vos secrets restent sur cette machine.
  </p>
  <div class="lock-actions">
    <button class="btn btn--primary btn--lg btn--full" onclick={onOpen}>
      <Icon name="unlock" class="icon--sm" />Ouvrir un coffre…
    </button>
    <button class="btn btn--outlined btn--lg btn--full" onclick={onCreate}>
      <Icon name="plus" class="icon--sm" />Créer un coffre…
    </button>
  </div>
  <div class="demo-note">
    <Icon name="info" class="icon--sm" />
    <p>
      Compatible KeePass : un fichier <span class="mono">.kdbx</span>
      local, zéro connaissance, aucune donnée envoyée.
    </p>
  </div>
</div>

<style>
  .demo-note {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    margin-top: 4px;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: var(--md-sys-color-secondary-container);
    color: var(--md-sys-color-on-secondary-container);
    font-size: 12.5px;
    line-height: 1.55;
  }

  .demo-note :global(.icon) {
    margin-top: 1px;
    color: var(--md-sys-color-secondary);
  }

  .demo-note .mono {
    font-size: 12px;
  }
</style>
