<script lang="ts">
  import type { HistoryItem } from "#lib/types.ts";
  import Icon from "../Icon.svelte";

  let {
    history,
    onrestorehistory,
  }: {
    history: HistoryItem[];
    onrestorehistory: (index: number) => void;
  } = $props();
</script>

<section class="detail-section" aria-label="Historique">
  <h3 class="section-title">Historique ({history.length})</h3>
  <div class="cred-panel">
    {#each history as item (item.index)}
      <div class="cred-row">
        <span class="cred-row__label" title={item.title}
          >{item.title || "(sans titre)"}</span
        >
        <div class="cred-row__value">
          <span class="cred-row__text"
            >{item.username || "Identifiant non renseigné"}{item.tags.length > 0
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
