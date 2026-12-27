<script setup lang="ts">
import type { PortalItem } from '~/composables/usePortalSite'

/** Contenu d'un document du portail, selon son type. */
defineProps<{ item: PortalItem }>()
</script>

<template>
  <div>
  <img v-if="item.canvas" class="pc-canvas" :src="`${item.files}canvas.svg`" :alt="item.title" />
  <DocViewer v-if="item.html" :key="item.key" :html="item.html" class="pc-prose" />
  </div>
</template>

<style scoped>
.pc-prose { font-size: 17px; line-height: 1.7; }
.pc-prose :deep(.ProseMirror) { font-size: inherit; line-height: inherit; }
.pc-prose :deep(.ProseMirror > p) { margin: .7em 0; }
.pc-prose :deep(.ProseMirror p) { text-wrap: pretty; }
.pc-prose :deep(.ProseMirror > :first-child) { margin-top: 0; }
.pc-prose :deep(:is(h1, h2, h3, h4)) { scroll-margin-top: 24px; text-wrap: balance; }
/* Rien ne dépasse de la colonne : un tableau ou une formule trop larges défilent dans leur propre cadre. */
.pc-prose :deep(.tableWrapper), .pc-prose :deep(.katex-display) { max-width: 100%; overflow-x: auto; overflow-y: hidden; }
.pc-canvas { display: block; width: 100%; height: auto; max-height: 80vh; margin: 0 0 28px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); object-fit: contain; }
/* La poignée de hauteur d'un graphe ne sert qu'à l'écriture. */
.pc-prose :deep(.gr-host) { resize: none; }
@media (max-width: 639px) {
  .pc-prose { font-size: 16px; line-height: 1.65; }
  /* Colonnes lisibles plutôt que mots coupés : le tableau défile dans son cadre. */
  .pc-prose :deep(table) { table-layout: auto; width: max-content; min-width: 100%; }
  .pc-prose :deep(:is(th, td)) { min-width: 92px; max-width: 240px; overflow-wrap: normal; }
}
</style>
