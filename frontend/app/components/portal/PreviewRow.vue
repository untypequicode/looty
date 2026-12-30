<script setup lang="ts">
import type { PreviewEntry, PreviewNotes } from '~/composables/usePortal'
import { PORTAL_ICONS } from './icons'
import { useI18n } from '~/composables/useI18n'

/** Un élément de l'aperçu de publication, et ceux qu'il porte. */
const props = withDefaults(defineProps<{ entry: PreviewEntry; excluded: Set<string>; all: boolean; depth?: number }>(), { depth: 0 })
const emit = defineEmits<{ toggle: [key: string] }>()
const { t } = useI18n()
const COUNTED = ['boards', 'agendas', 'mentions', 'links', 'external', 'missing', 'embeds', 'site_files', 'run_files'] as const satisfies readonly (keyof PreviewNotes)[]
const FLAGS = ['no_pdf'] as const
const notes = computed(() => [
  ...COUNTED.filter((k) => props.entry.notes[k] > 0).map((k) => t(`portal.publishing.notes.${k}`, { count: props.entry.notes[k] })),
  ...FLAGS.filter((k) => props.entry.notes[k]).map((k) => t(`portal.publishing.notes.${k}`)),
])
/** Décochable : ce qui sortirait autrement avec cette publication. */
const choice = computed(() => props.entry.kind !== 'section' && (props.entry.reason === null || props.entry.reason === 'excluded') && (props.entry.status !== 'unchanged'))
const touched = (e: PreviewEntry): boolean => (e.status !== 'unchanged' && e.status !== 'section') || e.children.some(touched)
const shown = computed(() => props.all || touched(props.entry))
const label = computed(() => props.entry.title || t(props.entry.reason ? 'portal.row.unreadable' : 'docs.untitled'))
</script>

<template>
  <template v-if="shown">
    <li class="pr" :class="[entry.status, { head: entry.kind === 'section' }]" :style="{ '--d': depth }">
      <input v-if="choice" type="checkbox" class="pr-box" :checked="!excluded.has(entry.key)" :aria-label="t('portal.publishing.include', { title: label })" @change="emit('toggle', entry.key)" />
      <span v-else class="pr-box none" />
      <span v-if="entry.icon" class="pr-emoji" aria-hidden="true">{{ entry.icon }}</span>
      <component v-else :is="PORTAL_ICONS[entry.type] ?? PORTAL_ICONS.page" :size="15" class="pr-ic" aria-hidden="true" />
      <span class="pr-main">
        <span class="pr-title">{{ label }}</span>
        <span v-if="entry.workspace" class="pr-note">{{ t('portal.fromSpace', { name: entry.workspace.name }) }}</span>
        <span v-for="n in notes" :key="n" class="pr-note">{{ n }}</span>
        <span v-if="entry.reason && entry.reason !== 'excluded'" class="pr-note">{{ t(`portal.reason.${entry.reason}`) }}</span>
      </span>
      <span v-if="entry.status !== 'section'" class="pr-state">{{ t(`portal.status.${entry.status}`) }}</span>
    </li>
    <PortalPreviewRow v-for="c in entry.children" :key="c.key" :entry="c" :excluded="excluded" :all="all" :depth="depth + 1" @toggle="emit('toggle', $event)" />
  </template>
</template>

<style scoped>
.pr { display: flex; align-items: flex-start; gap: 9px; padding: 9px 14px 9px calc(12px + var(--d) * 18px); line-height: 20px; }
.pr + .pr { border-top: 1px solid var(--border); }
.pr-box { flex: none; width: 16px; height: 16px; margin: 2px 0; accent-color: var(--accent); cursor: pointer; }
.pr-box.none { cursor: default; }
.pr.head .pr-box.none { display: none; }
.pr-ic { flex: none; margin-top: 2.5px; color: var(--text-3); }
.pr-emoji { flex: none; width: 15px; text-align: center; font-size: 13px; }
.pr-main { flex: 1; min-width: 0; display: flex; flex-direction: column; }
.pr-title { color: var(--text); font-size: var(--fs-lg); overflow-wrap: anywhere; }
.pr.head .pr-title { font-weight: 600; }
.pr-note { color: var(--text-2); font-size: var(--fs-sm); line-height: 18px; }
.pr-state { flex: none; max-width: 38%; color: var(--text-2); font-size: var(--fs-sm); text-align: right; }
.pr.new .pr-state { color: var(--accent-text); font-weight: 500; }
.pr.changed .pr-state { color: var(--text); font-weight: 500; }
</style>
