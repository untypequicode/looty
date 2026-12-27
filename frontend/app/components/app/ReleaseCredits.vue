<script setup lang="ts">
import { useI18n } from '~/composables/useI18n'
import type { Release } from '~/composables/useReleases'

// Personnes derrière une version : pseudo et lien GitHub, sans avatar (une instance n'appelle pas GitHub).
const props = defineProps<{ release: Release }>()
const { t } = useI18n()
const rows = computed(() => [
  { label: t('releases.contributors'), people: props.release.contributors ?? [] },
  { label: t('releases.thanks'), people: props.release.thanks ?? [] },
].filter((r) => r.people.length))
</script>

<template>
  <dl v-if="rows.length" class="credits">
    <div v-for="r in rows" :key="r.label">
      <dt>{{ r.label }}</dt>
      <dd v-for="p in r.people" :key="p.login"><a :href="`https://github.com/${p.login}`" target="_blank" rel="noopener">@{{ p.login }}</a></dd>
    </div>
  </dl>
</template>

<style scoped>
.credits { margin: 10px 0 0; display: flex; flex-direction: column; gap: 2px; font-size: var(--fs-sm); line-height: 1.5; color: var(--text-2); }
.credits div { display: flex; flex-wrap: wrap; column-gap: 8px; }
.credits dd { margin: 0; }
.credits a { color: var(--text); font-weight: 500; text-decoration: underline; text-decoration-color: var(--border-strong); text-underline-offset: 2px; }
.credits a:hover { color: var(--accent-text, var(--accent)); text-decoration-color: currentColor; }
</style>
