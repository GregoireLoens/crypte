<script lang="ts">
  import { onMount } from "svelte";
  import type { EntryInfo } from "#lib/types.ts";
  import { domainFromUrl, initials, toneFor } from "#lib/format.ts";
  import Icon from "./Icon.svelte";

  type Action = {
    id: string;
    label: string;
    sub: string;
    icon: string;
    keywords: string;
    run: () => void;
  };

  let {
    entries,
    onselectentry,
    onaction,
    onclose,
  }: {
    entries: EntryInfo[];
    onselectentry: (uuid: string) => void;
    onaction: (id: string) => void;
    onclose: () => void;
  } = $props();

  let dialogEl = $state<HTMLDialogElement | null>(null);
  let inputEl = $state<HTMLInputElement | null>(null);
  let query = $state("");
  let activeIndex = $state(0);

  const actions = $derived<Action[]>([
    {
      id: "new",
      label: "Nouvelle entrée",
      sub: "Ajouter un identifiant au coffre",
      icon: "add",
      keywords: "ajouter creer nouvelle entree",
      run: () => onaction("new"),
    },
    {
      id: "all",
      label: "Toutes les entrées",
      sub: "Ouvrir le coffre",
      icon: "grid_view",
      keywords: "coffre toutes entrees",
      run: () => onaction("all"),
    },
    {
      id: "favorites",
      label: "Favoris",
      sub: "Afficher les entrées favorites",
      icon: "star",
      keywords: "favoris etoile",
      run: () => onaction("favorites"),
    },
    {
      id: "review",
      label: "À vérifier",
      sub: "Mots de passe faibles ou réutilisés",
      icon: "shield",
      keywords: "audit verifier faible reutilise",
      run: () => onaction("review"),
    },
    {
      id: "recent",
      label: "Récents",
      sub: "Entrées modifiées récemment",
      icon: "history",
      keywords: "recents historique",
      run: () => onaction("recent"),
    },
    {
      id: "generator",
      label: "Générateur de mots de passe",
      sub: "Créer un mot de passe unique",
      icon: "key",
      keywords: "generateur mot de passe",
      run: () => onaction("generator"),
    },
    {
      id: "settings",
      label: "Réglages",
      sub: "Apparence, sécurité, données",
      icon: "settings",
      keywords: "reglages parametres theme",
      run: () => onaction("settings"),
    },
    {
      id: "backup",
      label: "Créer une sauvegarde .bak",
      sub: "Instantané horodaté du coffre",
      icon: "backup",
      keywords: "sauvegarde backup bak copie instantane",
      run: () => onaction("backup"),
    },
    {
      id: "theme",
      label: "Basculer le thème",
      sub: "Changer l’apparence du coffre",
      icon: "dark_mode",
      keywords: "theme clair sombre apparence",
      run: () => onaction("theme"),
    },
    {
      id: "lock",
      label: "Verrouiller le coffre",
      sub: "Masquer les secrets",
      icon: "lock",
      keywords: "verrouiller lock",
      run: () => onaction("lock"),
    },
  ]);

  function normalize(value: string) {
    return value
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLowerCase()
      .trim();
  }

  const filteredActions = $derived.by(() => {
    const q = normalize(query);
    if (!q) return actions;
    return actions.filter((action) =>
      normalize(`${action.label} ${action.keywords}`).includes(q),
    );
  });

  const filteredEntries = $derived.by(() => {
    const q = normalize(query);
    return entries
      .filter((entry) => {
        if (!q) return true;
        return normalize(
          [entry.title, entry.username, entry.group, domainFromUrl(entry.url)].join(" "),
        ).includes(q);
      })
      .slice(0, q ? 7 : 5);
  });

  type PaletteItem = { type: "action"; action: Action } | { type: "entry"; entry: EntryInfo };
  const items = $derived<PaletteItem[]>([
    ...filteredActions.map((action) => ({ type: "action" as const, action })),
    ...filteredEntries.map((entry) => ({ type: "entry" as const, entry })),
  ]);

  $effect(() => {
    if (activeIndex >= items.length) {
      activeIndex = Math.max(0, items.length - 1);
    }
  });

  function show() {
    const el = dialogEl;
    if (!el) return;
    if (typeof el.showModal === "function") {
      try {
        el.showModal();
      } catch {
        el.setAttribute("open", "");
      }
    } else {
      el.setAttribute("open", "");
    }
    requestAnimationFrame(() => inputEl?.focus());
  }

  function closeDialog() {
    const el = dialogEl;
    if (!el) return;
    if (el.open && typeof el.close === "function") {
      el.close();
    } else {
      el.removeAttribute("open");
      onclose();
    }
  }

  onMount(() => {
    show();
  });

  function runItem(item: PaletteItem | undefined) {
    if (!item) return;
    closeDialog();
    if (item.type === "action") item.action.run();
    else onselectentry(item.entry.uuid);
  }

  function onInput() {
    activeIndex = 0;
  }

  function onKeydown(event: KeyboardEvent) {
    if (!items.length) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      activeIndex = (activeIndex + 1) % items.length;
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      activeIndex = (activeIndex - 1 + items.length) % items.length;
    } else if (event.key === "Enter") {
      event.preventDefault();
      runItem(items[activeIndex]);
    } else if (event.key === "Home") {
      event.preventDefault();
      activeIndex = 0;
    } else if (event.key === "End") {
      event.preventDefault();
      activeIndex = items.length - 1;
    }
  }

  function onBackdropClick(event: MouseEvent) {
    if (event.target === dialogEl) closeDialog();
  }
</script>

<dialog
  bind:this={dialogEl}
  class="palette"
  aria-labelledby="palette-title"
  onclose={onclose}
  onclick={onBackdropClick}
>
  <h2 class="sr-only" id="palette-title">Palette de commandes</h2>
  <div class="palette__search">
    <Icon name="search" class="icon--sm" />
    <input
      bind:this={inputEl}
      class="palette__input"
      type="text"
      placeholder="Rechercher une entrée ou une action…"
      aria-label="Rechercher une entrée ou une action"
      autocomplete="off"
      spellcheck="false"
      aria-controls="palette-results"
      bind:value={query}
      oninput={onInput}
      onkeydown={onKeydown}
    />
    <kbd>Échap</kbd>
  </div>
  <div
    class="palette__results"
    id="palette-results"
    role="listbox"
    aria-label="Résultats"
  >
    {#if items.length === 0}
      <p class="palette__empty">
        Aucun résultat. Essayez « ajouter », « générer » ou le nom d’un service.
      </p>
    {:else}
      {#if filteredActions.length > 0}
        <p class="palette__group-label" role="presentation">Actions</p>
        {#each filteredActions as action, index (action.id)}
          <button
            class="palette__item palette__item--action"
            class:is-active={index === activeIndex}
            type="button"
            role="option"
            aria-selected={index === activeIndex}
            onclick={() => runItem({ type: "action", action })}
            onmouseenter={() => (activeIndex = index)}
          >
            <span class="palette__icon" aria-hidden="true"
              ><Icon name={action.icon} class="icon--sm" /></span
            >
            <span class="palette__text">
              <span class="palette__title">{action.label}</span>
              <span class="palette__sub">{action.sub}</span>
            </span>
          </button>
        {/each}
      {/if}
      {#if filteredEntries.length > 0}
        <p class="palette__group-label" role="presentation">Entrées</p>
        {#each filteredEntries as entry, index (entry.uuid)}
          {@const itemIndex = filteredActions.length + index}
          <button
            class="palette__item"
            class:is-active={itemIndex === activeIndex}
            type="button"
            role="option"
            aria-selected={itemIndex === activeIndex}
            onclick={() => runItem({ type: "entry", entry })}
            onmouseenter={() => (activeIndex = itemIndex)}
          >
            <span
              class="palette__icon tone-{toneFor(entry.uuid || entry.title)}"
              aria-hidden="true">{initials(entry.title)}</span
            >
            <span class="palette__text">
              <span class="palette__title">{entry.title || "(sans titre)"}</span>
              <span class="palette__sub"
                >{[domainFromUrl(entry.url), entry.username]
                  .filter(Boolean)
                  .join(" · ") || "Entrée du coffre"}</span
              >
            </span>
          </button>
        {/each}
      {/if}
    {/if}
  </div>
  <p class="palette__hint">
    <span><kbd>↑</kbd> <kbd>↓</kbd> naviguer</span>
    <span><kbd>Entrée</kbd> ouvrir</span>
    <span><kbd>Échap</kbd> fermer</span>
  </p>
</dialog>
