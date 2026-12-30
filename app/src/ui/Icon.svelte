<script lang="ts">
  let { path }: { path: string } = $props()
</script>

<!-- Only the drawings in catalog.ts get here. -->
<svg viewBox="0 0 24 24" aria-hidden="true">{@html path}</svg>
