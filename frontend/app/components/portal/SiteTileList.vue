<script setup lang="ts">
import { tileGroups, type PortalEntry } from '~/utils/portalNav'
import { PORTAL_ICONS } from './icons'
import { useI18n } from '~/composables/useI18n'

/**
 * Documents d'une section, rangés comme elle : à plat (les moins profonds, les sous-sections en intertitres) ou, `tree`,
 * avec dépliants. Sert à la tuile de l'accueil et à la page d'index de la section.
 */
defineProps<{ section: PortalEntry; tree: boolean }>()
const { t } = useI18n()
</script>

<template>
  <PortalSiteTileTree v-if="tree" :entries="section.children" />
  <div v-else class="tw">
    <template v-for="g in tileGroups(section)" :key="g.key">
      <h3 v-if="g.title" class="tw-sub">{{ g.title }}</h3>
      <ul>
        <li v-for="d in g.docs" :key="d.key"><NuxtLink :to="d.path!"><span v-if="d.icon" class="tw-emoji" aria-hidden="true">{{ d.icon }}</span><component :is="PORTAL_ICONS[d.type]" v-else :size="15" aria-hidden="true" /><span>{{ d.title || t('docs.untitled') }}</span></NuxtLink></li>
      </ul>
    </template>
  </div>
</template>

<style scoped>
.tw ul { list-style: none; margin: 0; padding: 0; }
.tw a { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 8px 10px; border-radius: var(--r-sm); color: var(--text); text-decoration: none; font-size: 15px; line-height: 1.4; }
.tw a span { min-width: 0; overflow-wrap: anywhere; }
.tw a svg { flex: none; color: var(--text-3); }
.tw a:hover { background: var(--bg-hover); }
.tw a:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.tw-emoji { flex: none; width: 15px; text-align: center; }
.tw-sub { margin: 14px 10px 2px; color: var(--text-2); font-size: var(--fs-md); font-weight: 600; line-height: 1.4; overflow-wrap: anywhere; }
.tw-sub:first-child { margin-top: 4px; }
</style>
