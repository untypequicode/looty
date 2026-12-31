<script setup lang="ts">
import { ArrowDown, ArrowUp, Eye, EyeOff, GripVertical, Pin, PinOff, RotateCcw } from 'lucide-vue-next'
import { VueDraggable } from 'vue-draggable-plus'
import { useWorkspace } from '~/composables/useWorkspace'
import { useSidebarLayout, useSidebarVersion } from '~/composables/useSidebarLayout'
import { SECTION_KEYS, USAGES, fromLists, inBar, ordered, presetPrefs, type SidebarPrefs, type Usage } from '~/utils/sidebarLayout'
import { useI18n } from '~/composables/useI18n'

/** Personnalisation de la barre latérale de cet espace : place, ordre et visibilité. */
const open = defineModel<boolean>('open', { default: false })
const { wsId } = useWorkspace()
const { t } = useI18n()
const { defs, all, sb, byDefault, save, reset } = useSidebarLayout(wsId)
const { legacy, switched, setLegacy } = useSidebarVersion()

// Sans l'icône : le glisser-déposer copie la ligne en JSON, qui perdrait un composant.
interface Row { key: string; label: string; visible: boolean }
const bar = ref<Row[]>([])
const rest = ref<Row[]>([])
const secs = ref<Row[]>([])
const usages = ref<Usage[]>([])
const secLabel = (k: string) => ({ personal: t('personal.title'), favorites: t('nav.favorites'), boards: t('nav.boards'), docs: t('nav.docs') })[k] ?? k
function fill(p: SidebarPrefs) {
  const rows = ordered(all.value.map((i) => i.key), p.order).map((k) => ({ key: k, label: defs[k]!.label(), visible: inBar(k, byDefault(k), p) }))
  bar.value = rows.filter((r) => r.visible)
  rest.value = rows.filter((r) => !r.visible)
  secs.value = ordered([...SECTION_KEYS], p.sectionOrder).map((k) => ({ key: k, label: secLabel(k), visible: !p.sectionHidden?.includes(k) }))
}
watch([open, legacy], ([o]) => { if (o) { usages.value = []; fill(sb.value) } }, { immediate: true })
function toggleUsage(u: Usage) {
  usages.value = usages.value.includes(u) ? usages.value.filter((x) => x !== u) : u === 'all' ? ['all'] : [...usages.value.filter((x) => x !== 'all'), u]
  fill(presetPrefs(usages.value, Object.keys(defs)))
}
function shift(list: Row[], i: number, d: number) {
  const j = i + d
  if (j < 0 || j >= list.length) return
  ;[list[i], list[j]] = [list[j]!, list[i]!]
}
function swap(from: Row[], to: Row[], i: number) { to.push(...from.splice(i, 1)) }
async function apply() {
  // Liens indisponibles ici (Moodle sans adresse…) : absents des listes, leurs réglages sont gardés.
  const kept = (l?: string[]) => (l ?? []).filter((k) => !all.value.some((i) => i.key === k))
  const next = fromLists(bar.value.map((r) => r.key), rest.value.map((r) => r.key), byDefault, usages.value.length ? {} : sb.value)
  await save({
    order: next.order,
    hidden: [...next.hidden!, ...kept(sb.value.hidden)],
    shown: [...next.shown!, ...kept(sb.value.shown)],
    sectionOrder: secs.value.map((r) => r.key),
    sectionHidden: secs.value.filter((r) => !r.visible).map((r) => r.key),
  })
  open.value = false
}
async function restore() { await reset(); open.value = false }
const lists = computed(() => [
  { id: 'bar', title: t('shell.inBar'), rows: bar.value, other: rest.value, icon: legacy.value ? EyeOff : PinOff, act: legacy.value ? t('sidebarLayout.hide') : t('shell.toTools') },
  { id: 'rest', title: legacy.value ? t('shell.hiddenList') : t('shell.inTools'), rows: rest.value, other: bar.value, icon: legacy.value ? Eye : Pin, act: legacy.value ? t('sidebarLayout.show') : t('shell.pin') },
])
const setRows = (id: string, rows: Row[]) => { if (id === 'bar') bar.value = rows; else rest.value = rows }
const sortable = { animation: 150, handle: '.sc-grip', ghostClass: 'sc-ghost' }
</script>

<template>
  <UiDialog v-model:open="open" :title="t('sidebarLayout.title')" :description="t('sidebarLayout.hint')" :width="460">
    <div class="sc">
      <template v-if="!legacy">
        <div id="sc-usages" class="sc-label">{{ t('shell.startFrom') }}</div>
        <div class="sc-usages" role="group" aria-labelledby="sc-usages">
          <button v-for="u in USAGES" :key="u" class="sc-usage" :aria-pressed="usages.includes(u)" @click="toggleUsage(u)">{{ t(`shell.usages.${u}`) }}</button>
        </div>
      </template>
      <template v-for="l in lists" :key="l.id">
        <div class="sc-label">{{ l.title }}</div>
        <VueDraggable :model-value="l.rows" class="sc-list" :data-list="l.id" group="sidebar" v-bind="sortable" @update:model-value="setRows(l.id, $event)">
          <div v-for="(r, i) in l.rows" :key="r.key" class="sc-row" :data-key="r.key">
            <GripVertical :size="14" class="sc-grip" aria-hidden="true" />
            <component :is="defs[r.key]!.icon" :size="15" class="faint" />
            <span class="sc-name">{{ r.label }}</span>
            <button :aria-label="`${t('sidebarLayout.up')} : ${r.label}`" :disabled="i === 0" @click="shift(l.rows, i, -1)"><ArrowUp :size="14" /></button>
            <button :aria-label="`${t('sidebarLayout.down')} : ${r.label}`" :disabled="i === l.rows.length - 1" @click="shift(l.rows, i, 1)"><ArrowDown :size="14" /></button>
            <button class="sc-swap" :aria-label="`${l.act} : ${r.label}`" :title="l.act" @click="swap(l.rows, l.other, i)"><component :is="l.icon" :size="14" /></button>
          </div>
        </VueDraggable>
      </template>
      <div class="sc-label">{{ t('sidebarLayout.sections') }}</div>
      <VueDraggable v-model="secs" class="sc-list" data-list="sections" v-bind="sortable">
        <div v-for="(r, i) in secs" :key="r.key" class="sc-row" :class="{ off: !r.visible }" :data-key="r.key">
          <GripVertical :size="14" class="sc-grip" aria-hidden="true" />
          <span class="sc-name">{{ r.label }}</span>
          <button :aria-label="`${t('sidebarLayout.up')} : ${r.label}`" :disabled="i === 0" @click="shift(secs, i, -1)"><ArrowUp :size="14" /></button>
          <button :aria-label="`${t('sidebarLayout.down')} : ${r.label}`" :disabled="i === secs.length - 1" @click="shift(secs, i, 1)"><ArrowDown :size="14" /></button>
          <button :aria-label="`${r.visible ? t('sidebarLayout.hide') : t('sidebarLayout.show')} : ${r.label}`" :aria-pressed="r.visible" @click="r.visible = !r.visible"><component :is="r.visible ? Eye : EyeOff" :size="14" /></button>
        </div>
      </VueDraggable>
      <button v-if="legacy || switched" class="sc-version" @click="setLegacy(!legacy)">{{ legacy ? t('shell.useNewBar') : t('shell.useOldBar') }}</button>
    </div>
    <template #footer>
      <UiButton variant="ghost" :icon="RotateCcw" class="sc-reset" @click="restore">{{ t('sidebarLayout.reset') }}</UiButton>
      <UiButton variant="ghost" @click="open = false">{{ t('common.cancel') }}</UiButton>
      <UiButton variant="primary" @click="apply">{{ t('common.save') }}</UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.sc { display: flex; flex-direction: column; gap: 2px; }
.sc-label { font-size: var(--fs-xs); font-weight: 600; color: var(--text-2); margin: 10px 0 4px; }
.sc-label:first-child { margin-top: 0; }
.sc-usages { display: flex; flex-wrap: wrap; gap: 6px; padding-bottom: 4px; }
.sc-usage { height: 28px; padding: 0 11px; border-radius: var(--r-full); border: 1px solid var(--border); background: var(--bg-card); color: var(--text-2); font-size: var(--fs-sm); }
.sc-usage:hover { background: var(--bg-hover); color: var(--text); }
.sc-usage[aria-pressed='true'] { border-color: var(--accent); background: var(--accent-soft); color: var(--text); }
/* Une liste vide reste une cible de dépôt. */
.sc-list { min-height: 34px; border-radius: var(--r-sm); }
.sc-row { display: flex; align-items: center; gap: 8px; height: 34px; padding: 0 6px 0 4px; border-radius: var(--r-sm); }
.sc-row:hover { background: var(--bg-hover); }
.sc-row.off .sc-name { color: var(--text-2); text-decoration: line-through; }
.sc-grip { flex: none; color: var(--text-3); cursor: grab; touch-action: none; }
.sc-ghost { opacity: .4; }
.sc-name { flex: 1; }
.sc-row button { width: 26px; height: 26px; display: grid; place-items: center; border-radius: var(--r-xs); color: var(--text-2); }
.sc-row button:focus-visible, .sc-usage:focus-visible, .sc-version:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
.sc-row button:hover:not(:disabled) { background: var(--bg-active); color: var(--text); }
.sc-row button:disabled { opacity: .3; }
.sc-version { align-self: flex-start; margin-top: 12px; color: var(--accent); font-size: var(--fs-sm); border-radius: var(--r-xs); }
.sc-version:hover { text-decoration: underline; }
.sc-reset { margin-right: auto; }
@media (pointer: coarse) { .sc-row { height: 44px; } .sc-row button { width: 36px; height: 36px; } .sc-usage { height: 36px; } }
</style>
