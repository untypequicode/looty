<script setup lang="ts">
import { ChevronRight } from 'lucide-vue-next'
import type { PortalEntry } from '~/utils/portalNav'
import { PORTAL_ICONS } from './icons'
import { useI18n } from '~/composables/useI18n'

/**
 * Tuile avec dépliants : une sous-section s'affiche ouverte, un document qui en porte d'autres fermé ;
 * le visiteur ouvre ou ferme l'un et l'autre.
 */
defineProps<{ entries: PortalEntry[] }>()
const { t } = useI18n()
const flipped = ref(new Set<string>())
const isOpen = (e: PortalEntry) => (e.path ? flipped.value.has(e.key) : !flipped.value.has(e.key))
function flip(key: string) {
  const s = new Set(flipped.value)
  if (!s.delete(key)) s.add(key)
  flipped.value = s
}
const uid = useId()
</script>

<template>
  <ul class="tt">
    <li v-for="e in entries" :key="e.key">
      <button v-if="!e.path" type="button" class="tt-sec" :aria-expanded="isOpen(e)" :aria-controls="`${uid}-${e.key}`" @click="flip(e.key)">
        <ChevronRight :size="15" class="tt-chev" aria-hidden="true" /><span>{{ e.title }}</span>
      </button>
      <div v-else class="tt-row">
        <NuxtLink :to="e.path"><span v-if="e.icon" class="tt-emoji" aria-hidden="true">{{ e.icon }}</span><component :is="PORTAL_ICONS[e.type]" v-else :size="15" aria-hidden="true" /><span>{{ e.title || t('docs.untitled') }}</span></NuxtLink>
        <button v-if="e.children.length" type="button" class="tt-fold" :aria-expanded="isOpen(e)" :aria-controls="`${uid}-${e.key}`" :aria-label="t(isOpen(e) ? 'portal.site.fold' : 'portal.site.unfold', { title: e.title || t('docs.untitled') })" @click="flip(e.key)">
          <ChevronRight :size="15" class="tt-chev" aria-hidden="true" />
        </button>
      </div>
      <div v-if="e.children.length" v-show="isOpen(e)" :id="`${uid}-${e.key}`" class="tt-in">
        <PortalSiteTileTree :entries="e.children" />
      </div>
    </li>
  </ul>
</template>

<style scoped>
.tt { list-style: none; margin: 0; padding: 0; }
.tt-row { display: flex; align-items: center; gap: 2px; }
.tt-row > a { flex: 1; min-width: 0; }
.tt a, .tt-sec { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 8px 10px; border-radius: var(--r-sm); color: var(--text); text-decoration: none; font-size: 15px; line-height: 1.4; }
.tt a span, .tt-sec span { min-width: 0; overflow-wrap: anywhere; }
.tt a svg { flex: none; color: var(--text-3); }
.tt a:hover, .tt-sec:hover, .tt-fold:hover { background: var(--bg-hover); }
.tt-sec { width: 100%; gap: 6px; border: 0; background: none; color: var(--text-2); font-size: var(--fs-md); font-weight: 600; text-align: left; cursor: pointer; }
.tt-fold { flex: none; display: grid; place-items: center; width: 36px; height: 36px; border: 0; border-radius: var(--r-sm); background: none; color: var(--text-2); cursor: pointer; }
.tt-chev { flex: none; transition: transform 160ms var(--ease-out); }
[aria-expanded='true'] > .tt-chev { transform: rotate(90deg); }
.tt a:focus-visible, .tt-sec:focus-visible, .tt-fold:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.tt-in { margin-left: 17px; padding-left: 6px; border-left: 1px solid var(--border); }
.tt-emoji { flex: none; width: 15px; text-align: center; }
@media (prefers-reduced-motion: reduce) { .tt-chev { transition: none; } }
</style>
