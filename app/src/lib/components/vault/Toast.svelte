<script lang="ts">
  import Icon from "#lib/components/Icon.svelte";
  import type { ToastMessage } from "#lib/vault/types.ts";

  let {
    toast,
    onclose,
  }: {
    toast: ToastMessage;
    onclose: () => void;
  } = $props();
</script>

<div class="toast" class:toast--error={toast.error} role="status">
  <Icon name={toast.icon ?? "check_circle"} class="icon--sm" />
  <span class="toast__message">{toast.message}</span>
  <button class="toast__action" type="button" onclick={onclose}>Fermer</button>
</div>
