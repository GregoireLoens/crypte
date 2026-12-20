<script lang="ts">
  // Icônes Material Symbols Rounded (police du design system) ; les noms
  // historiques du sprite précédent sont traduits vers les ligatures M3.
  const GLYPHS: Record<string, string> = {
    lock: "lock",
    unlock: "lock_open",
    search: "search",
    plus: "add",
    copy: "content_copy",
    edit: "edit",
    shield: "shield",
    "shield-check": "verified_user",
    check: "check",
    "check-circle": "check_circle",
    x: "close",
    alert: "error",
    warning: "warning",
    info: "info",
    eye: "visibility",
    "eye-off": "visibility_off",
    trash: "delete",
    globe: "language",
    person: "person",
    chevron: "expand_more",
    "chevron-right": "chevron_right",
    grid: "grid_view",
    star: "star",
    key: "key",
    settings: "settings",
    folder: "folder",
    clock: "schedule",
    "arrow-left": "arrow_back",
    download: "download",
    upload: "upload",
    history: "history",
    attachment: "attach_file",
    audit: "fact_check",
    refresh: "refresh",
  };

  let {
    name,
    fill = false,
    class: cls = "",
  }: { name: string; fill?: boolean; class?: string } = $props();

  const glyph = $derived(GLYPHS[name] ?? name);
</script>

<span class="material-symbols-rounded icon {fill ? 'icon--fill' : ''} {cls}" aria-hidden="true">
  {glyph}
</span>
