<script lang="ts">
  import type { CustomField } from "#lib/types.ts";
  import Icon from "../Icon.svelte";
  import { fieldValue } from "./format.ts";
  import type { CopiedState, CopyHandler } from "./types.ts";

  let {
    fields,
    revealedFields,
    copied,
    oncopy,
    ontogglefield,
  }: {
    fields: CustomField[];
    revealedFields: Record<string, boolean>;
    copied: CopiedState;
    oncopy: CopyHandler;
    ontogglefield: (name: string) => void;
  } = $props();
</script>

<section class="detail-section" aria-label="Champs personnalisés">
  <h3 class="section-title">Champs personnalisés</h3>
  <div class="cred-panel">
    {#each fields as field (field.name)}
      <div class="cred-row">
        <span class="cred-row__label" title={field.name}>{field.name}</span>
        <div class="cred-row__value">
          <span
            class="cred-row__text"
            class:mono={!field.protected || revealedFields[field.name]}
            class:cred-row__text--secret={field.protected}
            class:is-revealed={!field.protected || revealedFields[field.name]}
            title={field.protected && !revealedFields[field.name]
              ? "Valeur protégée"
              : field.value}
            >{fieldValue(field, Boolean(revealedFields[field.name]))}</span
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
                onclick={() => ontogglefield(field.name)}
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
              onclick={() => oncopy(field.value, "custom")}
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
