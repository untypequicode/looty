<script setup lang="ts">
import { BookCheck, Check, Search } from 'lucide-vue-next'
import type { Page } from '~/types'
import type { PortalNode } from '~/composables/usePortal'
import { buildTree, pageKindIcon, studyAsNode, type PageNode } from '~/composables/usePages'
import type { StudySummary } from '~/composables/useStudy'
import { useI18n } from '~/composables/useI18n'
import { fold } from '~/utils/fold'

/** Choix de documents de l'espace à relier au portail. Ceux qu'on ne peut pas relier disent pourquoi. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ pages: Page[]; studies: StudySummary[]; portalId: string; nodes: PortalNode[]; busy: boolean }>()
const emit = defineEmits<{ link: [items: { kind: 'page' | 'study'; id: string }[], withSubpages: boolean] }>()
const { t } = useI18n()
const query = ref('')
const picked = ref(new Set<string>())
const subpages = ref(true)
watch(open, (v) => { if (v) { query.value = ''; picked.value = new Set(); subpages.value = true } })

const linked = computed(() => new Set(props.nodes.map((n) => n.target_id).filter(Boolean)))
/** Pages propres de ce portail, autres portails et pages personnelles : rien à relier. */
const usable = computed(() => {
  const skip = new Set<string>(props.pages.filter((p) => p.default_view === 'portal' || p.private_to).map((p) => p.id))
  let grew = true
  while (grew) { grew = false; for (const p of props.pages) if (p.parent_id && skip.has(p.parent_id) && !skip.has(p.id)) { skip.add(p.id); grew = true } }
  return props.pages.filter((p) => !skip.has(p.id))
})
const flat = (l: PageNode[]): PageNode[] => l.flatMap((n) => [n, ...flat(n.children)])
/** Les entraînements se choisissent à leur place dans l'arbre. */
const all = computed(() => flat(buildTree([...usable.value, ...props.studies.filter((s) => !s.private_to).map(studyAsNode)])))
const shown = computed(() => {
  const q = fold(query.value.trim())
  return q ? all.value.filter((p) => fold(p.title).includes(q)).map((p) => ({ ...p, depth: 0 })) : all.value
})
const why = (p: Page) => (linked.value.has(p.id) ? t('portal.link.already') : p.can_edit === false ? t('portal.link.noRight') : '')
function toggle(p: Page) {
  if (why(p)) return
  const next = new Set(picked.value)
  if (!next.delete(p.id)) next.add(p.id)
  picked.value = next
}
const hasSubpages = computed(() => all.value.some((p) => picked.value.has(p.id) && p.children.some((c) => !c.study)))
/** Avec ses sous-pages, un document couvre celles qu'on a aussi cochées. */
function submit() {
  const parents = new Map(props.pages.map((p) => [p.id, p.parent_id ?? null]))
  const covered = (id: string) => { let c = parents.get(id) ?? null; for (let i = 0; c && i < 64; i++) { if (picked.value.has(c)) return true; c = parents.get(c) ?? null } return false }
  const chosen = all.value.filter((p) => picked.value.has(p.id) && (p.study || !(subpages.value && covered(p.id))))
  emit('link', chosen.map((p) => ({ kind: p.study ? 'study' as const : 'page' as const, id: p.id })), subpages.value && hasSubpages.value)
}
</script>

<template>
  <UiDialog v-model:open="open" :title="t('portal.link.title')" :description="t('portal.link.hint')" :width="560">
    <div class="ld">
      <label class="ld-search"><Search :size="15" aria-hidden="true" /><input v-model="query" type="search" :placeholder="t('portal.link.search')" :aria-label="t('portal.link.search')" /></label>
      <div class="ld-list" role="group" :aria-label="t('portal.link.title')">
        <button
          v-for="p in shown" :key="p.id" type="button" class="ld-row" role="checkbox" :aria-checked="picked.has(p.id)" :aria-disabled="!!why(p) || undefined" :class="{ on: picked.has(p.id), no: why(p) }"
          :style="{ paddingLeft: `${12 + p.depth * 18}px` }" @click="toggle(p)"
        >
          <span class="ld-box" :class="{ on: picked.has(p.id) }"><Check v-if="picked.has(p.id)" :size="12" :stroke-width="3" /></span>
          <span v-if="p.icon" class="ld-emoji" aria-hidden="true">{{ p.icon }}</span>
          <component :is="p.study ? BookCheck : pageKindIcon(p)" v-else :size="15" class="ld-ic" aria-hidden="true" />
          <span class="ld-name">{{ p.title || t('docs.untitled') }}</span>
          <span v-if="why(p)" class="ld-why">{{ why(p) }}</span>
        </button>
        <p v-if="!shown.length" class="ld-none">{{ t(all.length ? 'portal.link.noMatch' : 'portal.link.none') }}</p>
      </div>
      <label v-if="hasSubpages" class="ld-sub"><UiSwitch v-model="subpages" :label="t('portal.link.subpages')" /><span>{{ t('portal.link.subpages') }}<small>{{ t('portal.link.subpagesHint') }}</small></span></label>
    </div>
    <template #footer>
      <UiButton variant="ghost" @click="open = false">{{ t('common.cancel') }}</UiButton>
      <UiButton variant="primary" :disabled="!picked.size" :loading="busy" data-testid="portal-link-submit" @click="submit">{{ picked.size ? t('portal.link.submit', { count: picked.size }) : t('portal.link.submitNone') }}</UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.ld { display: flex; flex-direction: column; gap: 12px; }
.ld-search { display: flex; align-items: center; gap: 8px; height: 36px; padding: 0 10px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); color: var(--text-2); }
.ld-search:focus-within { border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
.ld-search input { flex: 1; min-width: 0; border: 0; outline: none; background: none; color: var(--text); font-size: var(--fs-lg); }
.ld-list { max-height: min(46vh, 420px); overflow-y: auto; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); }
.ld-row { display: flex; align-items: center; gap: 9px; width: 100%; min-height: 38px; padding: 6px 12px; text-align: left; color: var(--text); font-size: var(--fs-lg); }
.ld-row + .ld-row { border-top: 1px solid var(--border); }
.ld-row:hover:not(.no) { background: var(--bg-hover); }
.ld-row.on { background: var(--bg-selected); }
.ld-row:focus-visible { outline: none; box-shadow: inset 0 0 0 2px var(--border-focus); }
.ld-row.no { cursor: default; }
.ld-row.no .ld-name, .ld-row.no .ld-ic { color: var(--text-2); }
.ld-row.no .ld-box { opacity: .4; }
.ld-box { flex: none; width: 17px; height: 17px; display: grid; place-items: center; border-radius: var(--r-xs); box-shadow: inset 0 0 0 1.5px var(--border-strong); color: var(--text-on-accent); }
.ld-box.on { background: var(--accent); box-shadow: none; }
.ld-ic { flex: none; color: var(--text-3); }
.ld-emoji { flex: none; width: 15px; text-align: center; font-size: 13px; }
.ld-name { flex: 1; min-width: 0; overflow-wrap: anywhere; }
.ld-why { flex: none; max-width: 45%; color: var(--text-2); font-size: var(--fs-sm); text-align: right; }
.ld-none { margin: 0; padding: 20px 16px; color: var(--text-2); text-align: center; }
.ld-sub { display: flex; align-items: flex-start; gap: 10px; font-weight: 500; }
.ld-sub small { display: block; margin-top: 2px; color: var(--text-2); font-size: var(--fs-sm); font-weight: 400; }
@media (pointer: coarse) { .ld-row { min-height: 46px; } .ld-search { height: 44px; } }
</style>
