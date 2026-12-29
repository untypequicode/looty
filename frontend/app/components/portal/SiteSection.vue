<script setup lang="ts">
import { readingOrder, type PortalEntry } from '~/utils/portalNav'
import { useI18n } from '~/composables/useI18n'

/** Page d'index d'une section : son titre, puis ses documents rangés comme elle, comme sur sa tuile. */
const props = defineProps<{ section: PortalEntry; tree: boolean }>()
const { t } = useI18n()
const count = computed(() => readingOrder(props.section.children).length)
</script>

<template>
  <div class="psec">
    <header>
      <h1>{{ section.title || t('docs.untitled') }}</h1>
      <p>{{ t('portal.site.docCount', { count }) }}</p>
    </header>
    <PortalSiteTileList :section="section" :tree="tree" />
  </div>
</template>

<style scoped>
.psec header { margin-bottom: 20px; }
.psec h1 { margin: 0 0 6px; font-family: var(--font-display); font-size: 34px; font-weight: 700; line-height: 1.15; letter-spacing: -.02em; text-wrap: balance; overflow-wrap: anywhere; }
.psec p { margin: 0; color: var(--text-2); }
.psec :deep(.tw), .psec :deep(.tt) { margin-left: -10px; }
@media (max-width: 639px) { .psec h1 { font-size: 28px; } }
</style>
