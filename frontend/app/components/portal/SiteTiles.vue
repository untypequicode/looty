<script setup lang="ts">
import { ArrowRight, Search } from 'lucide-vue-next'
import type { PortalSite } from '~/composables/usePortalSite'
import { readingOrder, type PortalEntry } from '~/utils/portalNav'
import { PORTAL_ICONS } from './icons'
import { useI18n } from '~/composables/useI18n'

/** Accueil en tuiles : une par section, avec ses premiers documents ; les documents sans section d'abord. */
const props = defineProps<{ site: PortalSite }>()
const emit = defineEmits<{ search: [] }>()
const { t } = useI18n()
const SHOWN = 5
const loose = computed(() => props.site.nav.filter((e) => e.type !== 'section'))
const sections = computed(() => props.site.nav.filter((e) => e.type === 'section').map((s) => ({ s, docs: s.children.filter((c) => c.path), all: readingOrder(s.children) })).filter((x) => x.all.length))
/** Section faite de sous-sections : leurs premiers documents. */
const first = (x: { docs: PortalEntry[]; all: PortalEntry[] }) => (x.docs.length ? x.docs : x.all).slice(0, SHOWN)
</script>

<template>
  <div class="tl">
    <header>
      <img v-if="site.logo" :src="site.logo" alt="" class="tl-logo" />
      <h1>{{ site.title }}</h1>
      <button type="button" class="tl-search" @click="emit('search')"><Search :size="17" aria-hidden="true" /> {{ t('portal.site.searchIn') }}</button>
    </header>
    <ul v-if="loose.length" class="tl-loose">
      <li v-for="e in loose" :key="e.key"><NuxtLink :to="e.path!"><span v-if="e.icon" aria-hidden="true">{{ e.icon }}</span><component :is="PORTAL_ICONS[e.type]" v-else :size="17" aria-hidden="true" /><span>{{ e.title || t('docs.untitled') }}</span><ArrowRight :size="15" class="tl-arrow" aria-hidden="true" /></NuxtLink></li>
    </ul>
    <div class="tl-grid">
      <section v-for="x in sections" :key="x.s.key">
        <h2>{{ x.s.title }}</h2>
        <ul>
          <li v-for="d in first(x)" :key="d.key"><NuxtLink :to="d.path!"><span v-if="d.icon" class="tl-emoji" aria-hidden="true">{{ d.icon }}</span><component :is="PORTAL_ICONS[d.type]" v-else :size="15" aria-hidden="true" /><span>{{ d.title || t('docs.untitled') }}</span></NuxtLink></li>
        </ul>
        <NuxtLink v-if="x.all.length > first(x).length" :to="x.all[0]!.path!" class="tl-all">{{ t('portal.site.allDocs', { count: x.all.length }) }}</NuxtLink>
      </section>
    </div>
  </div>
</template>

<style scoped>
.tl header { margin-bottom: 36px; }
.tl-logo { display: block; max-width: 220px; max-height: 64px; margin-bottom: 20px; object-fit: contain; }
.tl h1 { margin: 0 0 20px; font-family: var(--font-display); font-size: 40px; font-weight: 700; line-height: 1.12; letter-spacing: -.025em; text-wrap: balance; overflow-wrap: anywhere; }
.tl-search { display: flex; align-items: center; gap: 10px; width: 100%; max-width: 460px; height: 44px; padding: 0 14px; border: 1px solid var(--border-strong); border-radius: var(--r-md); background: var(--bg-input); color: var(--text-2); font-size: var(--fs-lg); text-align: left; }
.tl-search:hover { color: var(--text); border-color: var(--border-focus); }
.tl ul { list-style: none; margin: 0; padding: 0; }
.tl a { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 8px 10px; border-radius: var(--r-sm); color: var(--text); text-decoration: none; font-size: 15px; line-height: 1.4; }
.tl a span { min-width: 0; overflow-wrap: anywhere; }
.tl a svg { flex: none; color: var(--text-3); }
.tl a:hover { background: var(--bg-hover); }
.tl a:focus-visible, .tl-search:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.tl-emoji { flex: none; width: 15px; text-align: center; }
.tl .tl-loose { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 300px), 1fr)); gap: 10px 16px; margin-bottom: 28px; }
.tl-loose a { height: 100%; min-height: 52px; padding: 12px 16px; border: 1px solid var(--border-strong); border-radius: var(--r-md); background: var(--bg-card); font-weight: 600; }
.tl-loose a:hover { background: var(--bg-card-hover); }
.tl-arrow { margin-left: auto; }
.tl-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 300px), 1fr)); gap: 16px; align-items: start; }
.tl-grid section { padding: 18px 10px 12px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); }
.tl-grid h2 { margin: 0 10px 8px; font-family: var(--font-display); font-size: 18px; font-weight: 600; line-height: 1.3; overflow-wrap: anywhere; }
.tl .tl-all { color: var(--accent-text); font-weight: 500; font-size: var(--fs-md); }
@media (max-width: 639px) { .tl h1 { font-size: 30px; } .tl header { margin-bottom: 28px; } }
</style>
