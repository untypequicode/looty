<script setup lang="ts">
import { BookOpenText, Check, CircleUserRound, FileText, GraduationCap, Kanban, LayoutGrid, Upload, Users } from 'lucide-vue-next'
import type { Component } from 'vue'
import { USAGES, presetPrefs, type Usage } from '~/utils/sidebarLayout'
import { useBoards } from '~/composables/useBoards'
import { useI18n } from '~/composables/useI18n'
import { usePages } from '~/composables/usePages'
import { useSidebarLayout } from '~/composables/useSidebarLayout'
import { useTemplates, type Template } from '~/composables/useTemplates'
import { links, useWorkspace } from '~/composables/useWorkspace'

/**
 * Espace qui vient d'être créé : ce qu'on veut y faire (`?first`, premier espace de la personne), puis de quoi partir.
 * Tout se passe : l'espace existe déjà et l'accueil reste à un clic.
 */
definePageMeta({ layout: false })
const { t } = useI18n()
const route = useRoute()
const { wsId, workspace } = useWorkspace()
const { defs, save } = useSidebarLayout(wsId)
const { createBoard } = useBoards()
const { createPage } = usePages()
const { data: templates } = useTemplates(wsId)

const step = ref<'use' | 'from'>('first' in route.query ? 'use' : 'from')
const ICONS: Record<Usage, Component> = { notes: BookOpenText, projects: Users, personal: CircleUserRound, study: GraduationCap, all: LayoutGrid }
const picked = ref<Usage[]>([])
const toggle = (u: Usage) => { picked.value = picked.value.includes(u) ? picked.value.filter((x) => x !== u) : u === 'all' ? ['all'] : [...picked.value.filter((x) => x !== 'all'), u] }

const busy = ref('')
async function next() {
  busy.value = 'use'
  try {
    if (picked.value.length) await save(presetPrefs(picked.value, Object.keys(defs)))
    step.value = 'from'
  } finally { busy.value = '' }
}
const home = () => navigateTo(links.home(wsId.value))
const importOpen = ref(false)
async function use(x: Template) {
  busy.value = x.id
  try {
    if (x.kind === 'board') await createBoard(x.name, true, wsId.value, false, x.id)
    else await navigateTo(links.doc(wsId.value, (await createPage({ templateId: x.id })).id))
  } finally { busy.value = '' }
}

const title = ref<HTMLElement | null>(null)
watch(step, () => nextTick(() => title.value?.focus()))
useHead({ title: () => t(step.value === 'use' ? 'start.useTitle' : 'start.fromTitle') })
</script>

<template>
  <AuthShell :width="600" top class="start">
    <template v-if="step === 'use'">
      <h1 ref="title" class="entry-title" tabindex="-1">{{ t('start.useTitle') }}</h1>
      <p class="entry-sub">{{ t('start.useHint') }}</p>
      <div class="s-list">
        <button v-for="u in USAGES" :key="u" class="s-card" :class="{ on: picked.includes(u) }" :data-use="u" :aria-pressed="picked.includes(u)" @click="toggle(u)">
          <component :is="ICONS[u]" :size="20" class="s-icon" />
          <span class="s-text"><b>{{ t(`shell.usages.${u}`) }}</b><small>{{ t(`start.uses.${u}`) }}</small></span>
          <span class="s-check"><Check v-if="picked.includes(u)" :size="14" /></span>
        </button>
      </div>
      <footer class="s-foot">
        <UiButton variant="ghost" @click="step = 'from'">{{ t('start.later') }}</UiButton>
        <UiButton variant="primary" :loading="busy === 'use'" :disabled="!picked.length" @click="next">{{ t('start.next') }}</UiButton>
      </footer>
    </template>
    <template v-else>
      <h1 ref="title" class="entry-title" tabindex="-1">{{ t('start.fromTitle') }}</h1>
      <p class="entry-sub">{{ t('start.fromHint', { name: workspace.data.value?.personal ? t('personal.title') : workspace.data.value?.name ?? '' }) }}</p>
      <div class="s-list">
        <button class="s-card" data-from="import" @click="importOpen = true">
          <Upload :size="20" class="s-icon" /><span class="s-text"><b>{{ t('start.import') }}</b><small>{{ t('start.importHint') }}</small></span>
        </button>
        <button class="s-card" data-from="empty" @click="home">
          <FileText :size="20" class="s-icon" /><span class="s-text"><b>{{ t('start.empty') }}</b><small>{{ t('start.emptyHint') }}</small></span>
        </button>
      </div>
      <template v-if="templates?.length">
        <h2 class="s-sub">{{ t('start.template') }}</h2>
        <div class="s-tpls">
          <button v-for="x in templates" :key="x.id" class="s-tpl" :disabled="!!busy" :data-template="x.id" @click="use(x)">
            <UiSpinner v-if="busy === x.id" :size="15" /><component :is="x.kind === 'board' ? Kanban : FileText" v-else :size="15" /> <span class="truncate">{{ x.name }}</span>
          </button>
        </div>
      </template>
      <LazyDocImportDialog v-if="importOpen" v-model:open="importOpen" />
    </template>
  </AuthShell>
</template>

<style scoped>
.entry-title:focus { outline: none; }
.s-list { display: grid; gap: 8px; }
.s-card { display: flex; align-items: center; gap: 12px; padding: 12px 14px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); color: var(--text); text-align: left; }
.s-card:hover { background: var(--bg-hover); }
.s-card:focus-visible, .s-tpl:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 2px; }
.s-card.on { border-color: var(--accent); background: var(--accent-soft); }
.s-icon { flex: none; color: var(--text-2); }
.s-text { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
.s-text b { font-weight: 600; }
.s-text small { color: var(--text-2); font-size: var(--fs-sm); }
.s-check { flex: none; width: 20px; height: 20px; display: grid; place-items: center; border-radius: 50%; box-shadow: inset 0 0 0 1.5px var(--border-strong); color: var(--text-on-accent); }
.s-card.on .s-check { background: var(--accent); box-shadow: none; }
.s-foot { display: flex; justify-content: flex-end; gap: 8px; margin-top: 20px; }
.s-sub { margin: 20px 0 8px; color: var(--text-2); font-size: var(--fs-md); font-weight: 500; }
.s-tpls { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 8px; }
.s-tpl { display: flex; align-items: center; gap: 8px; min-height: 38px; padding: 0 12px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); color: var(--text); font-size: var(--fs-md); text-align: left; }
.s-tpl > svg { flex: none; color: var(--text-2); }
.s-tpl:hover:not(:disabled) { background: var(--bg-hover); }
.s-tpl:disabled { cursor: default; }
</style>
