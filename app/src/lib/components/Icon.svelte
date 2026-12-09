<script lang="ts">
  let { name, class: cls = "" }: { name: string; class?: string } = $props();
</script>

<svg class="icon {cls}" aria-hidden="true" focusable="false">
  <use href="#i-{name}"></use>
</svg>
