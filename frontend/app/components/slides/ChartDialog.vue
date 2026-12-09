<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ChartColumn, ChartLine, ChartPie, Plus, X } from 'lucide-vue-next'
import { useI18n } from '~/composables/useI18n'
import {
  CHART_MAX_CATEGORIES, CHART_MAX_LABEL, CHART_MAX_SERIES, CHART_TITLE_MAX, isChartKind, normalizeData, parseData, sampleData, serializeData,
  type ChartData, type ChartKind,
} from '~/slides/chart'

/**
 * « Graphique » : type (barres, lignes, secteurs), titre et petit tableau de données (12 catégories et 6 séries au plus).
 * Sert à l'insertion et à la modification ; émet les propriétés de l'élément, l'écriture est faite par l'éditeur.
 */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ initial?: { chart: string; title: string; data: string } | null }>()
const emit = defineEmits<{ (e: 'save', v: { props: Record<string, string>; alt: string }): void }>()
const { t } = useI18n()

const kind = ref<ChartKind>('bar')
const title = ref('')
const names = ref<string[]>([])
const cats = ref<string[]>([])
const cells = ref<string[][]>([])
const error = ref('')

function load(d: ChartData) {
  names.value = d.series.map((s) => s.name)
  cats.value = [...d.categories]
  cells.value = d.categories.map((_, i) => d.series.map((s) => String(s.values[i] ?? 0)))
}
watch(open, (o) => {
  if (!o) return
  error.value = ''
  const i = props.initial
  kind.value = i && isChartKind(i.chart) ? i.chart : 'bar'
  title.value = i?.title ?? ''
  load(i ? parseData(i.data) : sampleData())
})

const options = computed(() => [
  { value: 'bar' as const, label: t('slides.chart.kind.bar'), icon: ChartColumn },
  { value: 'line' as const, label: t('slides.chart.kind.line'), icon: ChartLine },
  { value: 'pie' as const, label: t('slides.chart.kind.pie'), icon: ChartPie },
])
const shown = computed(() => (kind.value === 'pie' ? 1 : names.value.length))
const canAddRow = computed(() => cats.value.length < CHART_MAX_CATEGORIES)
const canAddCol = computed(() => names.value.length < CHART_MAX_SERIES && kind.value !== 'pie')

function addRow() {
  if (!canAddRow.value) return
  cats.value.push(String(cats.value.length + 1))
  cells.value.push(names.value.map(() => '0'))
}
function delRow(i: number) { cats.value.splice(i, 1); cells.value.splice(i, 1) }
function addCol() {
  if (!canAddCol.value) return
  names.value.push(String(names.value.length + 1))
  for (const r of cells.value) r.push('0')
}
function delCol(j: number) { names.value.splice(j, 1); for (const r of cells.value) r.splice(j, 1) }

/** Entrée dans un champ valide ; sur un bouton ou un onglet, elle garde son rôle habituel. */
function onEnter(e: KeyboardEvent) {
  if ((e.target as HTMLElement).tagName === 'INPUT') save()
  else if ((e.target as HTMLElement).tagName === 'BUTTON') (e.target as HTMLElement).click()
}
function save() {
  error.value = ''
  const bad = cells.value.some((r) => r.some((c) => c.trim() !== '' && !Number.isFinite(Number(c.replace(',', '.')))))
  if (bad) { error.value = t('slides.chart.badNumber'); return }
  if (!cats.value.length || !names.value.length) { error.value = t('slides.chart.noData'); return }
  const d = normalizeData({ categories: cats.value, series: names.value.map((n, j) => ({ name: n, values: cells.value.map((r) => r[j] ?? '0') })) })
  const data = serializeData(d)
  if (!data) { error.value = t('slides.chart.tooLarge'); return }
  const name = title.value.trim().slice(0, CHART_TITLE_MAX)
  emit('save', { props: { chart: kind.value, data, ...(name ? { title: name } : {}) }, alt: '' })
  open.value = false
}
</script>

<template>
  <UiDialog v-model:open="open" :title="initial ? t('slides.chart.edit') : t('slides.chart.title')" :width="680">
    <div class="cd" data-chart-dialog @keydown.enter.prevent="onEnter">
      <UiSegmented v-model="kind" :options="options" size="md" :aria-label="t('slides.chart.type')" />
      <label class="cd-field"><span>{{ t('slides.chart.titleLabel') }}</span>
        <UiInput v-model="title" type="text" :maxlength="CHART_TITLE_MAX" data-chart-title :placeholder="t('slides.chart.titleHint')" />
      </label>
      <p v-if="kind === 'pie'" class="cd-hint">{{ t('slides.chart.pieHint') }}</p>
      <div class="cd-wrap">
        <table class="cd-grid" data-chart-grid :aria-label="t('slides.chart.data')">
          <thead>
            <tr>
              <th scope="col"><span class="cd-sr">{{ t('slides.chart.category') }}</span></th>
              <th v-for="j in shown" :key="j" scope="col">
                <div class="cd-head">
                  <input v-model="names[j - 1]" type="text" :maxlength="CHART_MAX_LABEL" :aria-label="t('slides.chart.seriesName', { n: j })" :data-chart-series="j - 1" />
                  <button v-if="kind !== 'pie' && names.length > 1" type="button" class="cd-x" :aria-label="t('slides.chart.delSeries', { n: j })" @click="delCol(j - 1)"><X :size="13" aria-hidden="true" /></button>
                </div>
              </th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(_, i) in cats" :key="i">
              <th scope="row">
                <input v-model="cats[i]" type="text" :maxlength="CHART_MAX_LABEL" :aria-label="t('slides.chart.categoryName', { n: i + 1 })" :data-chart-cat="i" />
              </th>
              <td v-for="j in shown" :key="j">
                <input v-model="cells[i]![j - 1]" type="text" inputmode="decimal" class="num" :aria-label="t('slides.chart.cell', { row: i + 1, col: j })" :data-chart-cell="`${i}:${j - 1}`" />
              </td>
              <td class="cd-end"><button v-if="cats.length > 1" type="button" class="cd-x" :aria-label="t('slides.chart.delRow', { n: i + 1 })" @click="delRow(i)"><X :size="13" aria-hidden="true" /></button></td>
            </tr>
          </tbody>
        </table>
      </div>
      <div class="cd-actions">
        <UiButton :icon="Plus" :disabled="!canAddRow" data-chart-add-row @click="addRow">{{ t('slides.chart.addRow') }}</UiButton>
        <UiButton v-if="kind !== 'pie'" :icon="Plus" :disabled="!canAddCol" data-chart-add-col @click="addCol">{{ t('slides.chart.addSeries') }}</UiButton>
        <span class="cd-hint">{{ t('slides.chart.limits', { c: CHART_MAX_CATEGORIES, s: CHART_MAX_SERIES }) }}</span>
      </div>
      <p v-if="error" class="cd-error" role="alert" data-chart-error>{{ error }}</p>
      <div class="cd-actions end">
        <UiButton variant="ghost" @click="open = false">{{ t('common.cancel') }}</UiButton>
        <UiButton variant="primary" data-chart-save @click="save">{{ initial ? t('slides.chart.save') : t('slides.chart.add') }}</UiButton>
      </div>
    </div>
  </UiDialog>
</template>

<style scoped>
.cd { display: flex; flex-direction: column; gap: 12px; }
.cd-field { display: flex; flex-direction: column; gap: 4px; font-size: var(--fs-sm); color: var(--text-2); }
.cd-hint { margin: 0; font-size: var(--fs-xs); color: var(--text-2); }
.cd-error { margin: 0; font-size: var(--fs-sm); color: var(--red); }
.cd-wrap { overflow: auto; max-height: min(44vh, 360px); border: 1px solid var(--border); border-radius: var(--r-sm); }
.cd-grid { border-collapse: collapse; width: 100%; }
.cd-grid th, .cd-grid td { padding: 3px; font-weight: 400; text-align: left; }
.cd-grid thead th { position: sticky; top: 0; background: var(--bg-elevated); z-index: 1; }
.cd-grid input { width: 100%; min-width: 84px; height: 30px; padding: 0 8px; border-radius: var(--r-sm); background: var(--bg-input); border: 1px solid var(--border); color: var(--text); font: inherit; font-size: var(--fs-sm); }
.cd-grid input:focus-visible { outline: 2px solid var(--border-focus); outline-offset: -1px; border-color: var(--border-focus); }
.cd-grid input.num { text-align: right; font-variant-numeric: tabular-nums; }
.cd-head { display: flex; align-items: center; gap: 2px; }
.cd-end { width: 30px; }
.cd-x { display: inline-flex; align-items: center; justify-content: center; width: 24px; height: 24px; border-radius: var(--r-sm); color: var(--text-2); flex: none; }
.cd-x:hover { background: var(--bg-hover); color: var(--text); }
.cd-x:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 1px; }
.cd-actions { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
.cd-actions.end { justify-content: flex-end; }
.cd-sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
</style>
