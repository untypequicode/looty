<script setup lang="ts">
import { ChevronRight } from 'lucide-vue-next'
import type { PortalEntry } from '~/utils/portalNav'
import { PORTAL_ICONS } from './icons'
import { useI18n } from '~/composables/useI18n'

/** Arborescence du menu d'un portail : une section est un titre qui mène à sa page d'index, un document un lien. */
const props = withDefaults(defineProps<{ entries: PortalEntry[]; current: string | null; open: Set<string>; depth?: number }>(), { depth: 0 })
const emit = defineEmits<{ toggle: [key: string]; go: [] }>()
const { t } = useI18n()
const isOpen = (e: PortalEntry) => props.open.has(e.key)
</script>

<template>
  <ul class="pt" :class="{ root: !depth }">
    <li v-for="e in entries" :key="e.key" :class="{ sec: e.type === 'section' && !depth }">
      <div class="pt-row" :class="{ on: e.key === current, head: e.type === 'section' }" :style="{ '--d': depth }">
        <template v-if="e.type === 'section'">
          <NuxtLink v-if="e.index" :to="e.index" class="pt-link" :aria-current="e.key === current ? 'page' : undefined" @click="emit('go')"><span class="pt-label">{{ e.title }}</span></NuxtLink>
          <button v-if="e.index" type="button" class="pt-fold" :aria-expanded="isOpen(e)" :aria-label="t(isOpen(e) ? 'portal.site.fold' : 'portal.site.unfold', { title: e.title })" @click="emit('toggle', e.key)">
            <ChevronRight :size="14" class="pt-chev" :class="{ down: isOpen(e) }" aria-hidden="true" />
          </button>
          <button v-else type="button" class="pt-link" :aria-expanded="isOpen(e)" @click="emit('toggle', e.key)">
            <span class="pt-label">{{ e.title }}</span>
            <ChevronRight :size="14" class="pt-chev" :class="{ down: isOpen(e) }" aria-hidden="true" />
          </button>
        </template>
        <template v-else>
          <NuxtLink :to="e.path!" class="pt-link" :aria-current="e.key === current ? 'page' : undefined" @click="emit('go')">
            <span v-if="e.icon" class="pt-emoji" aria-hidden="true">{{ e.icon }}</span>
            <component :is="PORTAL_ICONS[e.type] ?? PORTAL_ICONS.page" v-else :size="15" :stroke-width="1.8" class="pt-ic" aria-hidden="true" />
            <span class="pt-label">{{ e.title || t('docs.untitled') }}</span>
          </NuxtLink>
          <button v-if="e.children.length" type="button" class="pt-fold" :aria-expanded="isOpen(e)" :aria-label="t(isOpen(e) ? 'portal.site.fold' : 'portal.site.unfold', { title: e.title })" @click="emit('toggle', e.key)">
            <ChevronRight :size="14" class="pt-chev" :class="{ down: isOpen(e) }" aria-hidden="true" />
          </button>
        </template>
      </div>
      <PortalSiteTree v-if="e.children.length && isOpen(e)" :entries="e.children" :current="current" :open="open" :depth="depth + 1" @toggle="emit('toggle', $event)" @go="emit('go')" />
    </li>
  </ul>
</template>

<style scoped>
.pt { list-style: none; margin: 0; padding: 0; }
.pt li + li.sec, .pt li.sec + li { margin-top: 18px; }
.pt-row { display: flex; align-items: center; border-radius: var(--r-sm); color: var(--text-2); }
.pt-link { flex: 1; min-width: 0; display: flex; align-items: flex-start; gap: 9px; min-height: 34px; padding: 7px 8px 7px calc(10px + var(--d) * 14px); border-radius: var(--r-sm); text-align: left; text-decoration: none; color: inherit; font-size: var(--fs-lg); line-height: 20px; }
.pt-row:not(.head):hover, .pt-row.head:has(a):hover { background: var(--bg-hover); color: var(--text); }
.pt-row.on, .pt-row.on:hover { background: var(--bg-selected); color: var(--text); }
.pt-row.on .pt-link { font-weight: 600; }
.pt-row.head { color: var(--text); }
.pt-row.head .pt-link { align-items: center; justify-content: space-between; font-family: var(--font-display); font-weight: 600; }
.pt-row.head:hover .pt-chev { color: var(--text); }
.pt-label { min-width: 0; overflow-wrap: anywhere; }
.pt-ic { flex: none; margin-top: 2.5px; color: var(--text-3); }
.pt-emoji { flex: none; width: 15px; font-size: 14px; text-align: center; }
.pt-row.on .pt-ic { color: var(--accent-text); }
.pt-chev { flex: none; color: var(--text-3); transition: transform var(--dur-fast) var(--ease); }
.pt-chev.down { transform: rotate(90deg); }
.pt-fold { flex: none; width: 32px; height: 34px; display: grid; place-items: center; align-self: flex-start; border-radius: var(--r-sm); }
.pt-link:focus-visible, .pt-fold:focus-visible { outline: none; box-shadow: inset 0 0 0 2px var(--border-focus); }
@media (pointer: coarse) {
  .pt-link { min-height: 44px; padding-top: 12px; padding-bottom: 12px; }
  .pt-fold { width: 44px; height: 44px; }
}
@media (prefers-reduced-motion: reduce) { .pt-chev { transition: none; } }
</style>
