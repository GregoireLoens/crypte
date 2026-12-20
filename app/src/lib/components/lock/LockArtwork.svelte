<script lang="ts">
  import Icon from "../Icon.svelte";
  import ThemeToggle from "../ThemeToggle.svelte";
</script>

<section class="lock-art" aria-label="Crypte">
  <div class="lock-art__top">
    <img
      class="lock-art__logo"
      src="/logo/crypte-horizontal.svg"
      width="174"
      height="58"
      alt="Crypte"
    />
    <ThemeToggle class="lock-art__theme" />
  </div>
  <div class="lock-art__body">
    <p class="lock-art__eyebrow">Gestionnaire de mots de passe local-first</p>
    <h2 class="lock-art__title">Vos secrets restent ici.</h2>
    <p class="lock-art__text">
      Chiffrés, locaux, sous votre contrôle. Votre coffre est un simple
      fichier <span class="mono">.kdbx</span> sur cette machine.
    </p>
  </div>
  <ul class="lock-art__points" aria-label="Principes de Crypte">
    <li><Icon name="shield" class="icon--sm" />Zero-knowledge</li>
    <li><Icon name="computer" class="icon--sm" />Local-first</li>
    <li><Icon name="code" class="icon--sm" />Code source disponible</li>
  </ul>
</section>

<style>
  .lock-art {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 36px;
    min-height: 100%;
    padding: clamp(24px, 4vw, 44px);
    background: var(--app-hero);
    color: var(--app-hero-ink);
  }

  .lock-art__top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .lock-art__logo {
    width: 174px;
    height: auto;
    border-radius: 14px;
    box-shadow: 0 8px 24px rgb(4 14 40 / 0.22);
  }

  .lock-art :global(.lock-art__theme) {
    color: var(--app-hero-ink);
    background: color-mix(in srgb, #ffffff 10%, transparent);
  }

  .lock-art :global(.lock-art__theme:hover) {
    background: color-mix(in srgb, #ffffff 18%, transparent);
    color: #ffffff;
  }

  .lock-art__body {
    display: grid;
    gap: 14px;
    max-width: 460px;
  }

  .lock-art__eyebrow {
    color: var(--app-hero-muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }

  .lock-art__title {
    font-size: clamp(38px, 5vw, 64px);
    font-weight: 700;
    letter-spacing: -0.045em;
    line-height: 1.02;
  }

  .lock-art__text {
    color: var(--app-hero-muted);
    font-size: clamp(14px, 1.4vw, 16px);
    line-height: 1.65;
  }

  .lock-art__text .mono {
    color: var(--app-hero-accent);
  }

  .lock-art__points {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .lock-art__points li {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-height: 36px;
    padding: 0 12px;
    border: 1px solid var(--app-hero-line);
    border-radius: 999px;
    color: var(--app-hero-ink);
    font-size: 12px;
    font-weight: 600;
  }

  .lock-art__points :global(.icon) {
    color: var(--app-hero-accent);
  }

  @media (max-width: 767px) {
    .lock-art {
      min-height: 0;
      gap: 22px;
      padding: 18px max(18px, env(safe-area-inset-left)) 24px;
    }

    .lock-art__logo {
      width: 140px;
      border-radius: 11px;
    }

    .lock-art__body {
      gap: 8px;
    }

    .lock-art__title {
      font-size: 32px;
    }

    .lock-art__text {
      display: none;
    }

    .lock-art__points {
      gap: 6px;
    }

    .lock-art__points li {
      min-height: 32px;
      padding: 0 10px;
      font-size: 11px;
    }
  }
</style>
