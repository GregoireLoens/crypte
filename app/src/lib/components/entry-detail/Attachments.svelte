<script lang="ts">
  import type { AttachmentInfo } from "#lib/types.ts";
  import Icon from "../Icon.svelte";
  import { formatBytes } from "#lib/format.ts";

  let {
    attachments,
    onattachmentadd,
    onattachmentexport,
    onattachmentremove,
  }: {
    attachments: AttachmentInfo[];
    onattachmentadd: () => void;
    onattachmentexport: (name: string) => void;
    onattachmentremove: (name: string) => void;
  } = $props();
</script>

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
  {#if attachments.length === 0}
    <p class="notes-text cred-none">Aucune pièce jointe.</p>
  {:else}
    <div class="cred-panel">
      {#each attachments as attachment (attachment.name)}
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
</style>
