<script setup lang="ts">
import { BookCheck, Check, Search } from 'lucide-vue-next'
import type { Page } from '~/types'
import type { PortalNode } from '~/composables/usePortal'
import { buildTree, pageKindIcon, studyAsNode, type PageNode } from '~/composables/usePages'
import type { StudySummary } from '~/composables/useStudy'
import { useI18n } from '~/composables/useI18n'
import { api } from '~/composables/api'
import { fold } from '~/utils/fold'

/** Choix de documents à relier au portail, de son espace ou d'un autre où l'on peut partager. Ceux qu'on ne peut pas relier disent pourquoi. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ pages: Page[]; studies: StudySummary[]; portalId: string; nodes: PortalNode[]; sources: () => Promise<{ id: string; name: string }[]>; busy: boolean }>()
const emit = defineEmits<{ link: [items: { kind: 'page' | 'study'; id: string }[], withSubpages: boolean] }>()
const { t } = useI18n()
const query = ref('')
const picked = ref(new Set<string>())
const subpages = ref(true)

// --- Espace d'où viennent les documents (`null` : celui du portail) ---
const spaces = ref<{ id: string; name: string }[]>([])
const from = ref<string | null>(null)
const fromOpen = ref(false)
const away = shallowRef<{ pages: Page[]; studies: StudySummary[] } | null>(null)
const failed = ref(false)
const choices = computed(() => [{ value: null, label: t('portal.link.here') }, ...spaces.value.map((s) => ({ value: s.id, label: s.name }))])
const fromName = computed(() => choices.value.find((c) => c.value === from.value)?.label ?? '')
async function pick(ws: string | null) {
  from.value = ws
  picked.value = new Set()
  query.value = ''
  away.value = null
  failed.value = false
  if (!ws) return
  try {
    const [pages, studies] = await Promise.all([api<Page[]>(`/api/workspaces/${ws}/pages`, { silent: true }), api<StudySummary[]>(`/api/study/sets?workspace_id=${ws}`, { silent: true })])
    if (from.value === ws) away.value = { pages, studies }
  } catch { if (from.value === ws) failed.value = true }
}
const pages = computed(() => (from.value ? away.value?.pages ?? [] : props.pages))
const studies = computed(() => (from.value ? away.value?.studies ?? [] : props.studies))
const loading = computed(() => !!from.value && !away.value && !failed.value)
watch(open, (v) => {
  if (!v) return
  subpages.value = true
  void pick(null)
  props.sources().then((s) => { spaces.value = s }).catch(() => { spaces.value = [] })
})

const linked = computed(() => new Set(props.nodes.map((n) => n.target_id).filter(Boolean)))
/** Pages propres de ce portail, autres portails et pages personnelles : rien à relier. */
const usable = computed(() => {
  const skip = new Set<string>(pages.value.filter((p) => p.default_view === 'portal' || p.private_to).map((p) => p.id))
  let grew = true
  while (grew) { grew = false; for (const p of pages.value) if (p.parent_id && skip.has(p.parent_id) && !skip.has(p.id)) { skip.add(p.id); grew = true } }
  return pages.value.filter((p) => !skip.has(p.id))
})
const flat = (l: PageNode[]): PageNode[] => l.flatMap((n) => [n, ...flat(n.children)])
/** Les entraînements se choisissent à leur place dans l'arbre. */
const all = computed(() => flat(buildTree([...usable.value, ...studies.value.filter((s) => !s.private_to).map(studyAsNode)])))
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
  const parents = new Map(pages.value.map((p) => [p.id, p.parent_id ?? null]))
  const covered = (id: string) => { let c = parents.get(id) ?? null; for (let i = 0; c && i < 64; i++) { if (picked.value.has(c)) return true; c = parents.get(c) ?? null } return false }
  const chosen = all.value.filter((p) => picked.value.has(p.id) && (p.study || !(subpages.value && covered(p.id))))
  emit('link', chosen.map((p) => ({ kind: p.study ? 'study' as const : 'page' as const, id: p.id })), subpages.value && hasSubpages.value)
}
</script>

<template>
  <UiDialog v-model:open="open" :title="t('portal.link.title')" :description="t('portal.link.hint')" :width="560">
    <div class="ld">
      <div v-if="spaces.length" class="ld-from">
        <span aria-hidden="true">{{ t('portal.link.from') }}</span>
        <UiCombobox v-model:open="fromOpen" :items="choices" :model-value="from" :width="320" @update:model-value="(v) => pick(v as string | null)">
          <UiSelectButton block :aria-label="`${t('portal.link.from')} : ${fromName}`" data-testid="portal-link-from">{{ fromName }}</UiSelectButton>
        </UiCombobox>
      </div>
      <p v-if="from" class="ld-note">{{ t('portal.link.fromHint') }}</p>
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
        <p v-if="loading" class="ld-none"><UiSpinner /></p>
        <p v-else-if="!shown.length" class="ld-none">{{ t(failed ? 'portal.link.failed' : all.length ? 'portal.link.noMatch' : 'portal.link.none') }}</p>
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
.ld-from { display: grid; grid-template-columns: auto minmax(0, 1fr); align-items: center; gap: 10px; font-weight: 500; }
.ld-note { margin: 0; color: var(--text-2); font-size: var(--fs-sm); line-height: 1.5; }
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
