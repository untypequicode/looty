<script setup lang="ts">
import { computed } from 'vue'
import type { SlideElement } from '~/slides/model'
import { chartColor, chartLabel, chartRows, isChartKind, layoutChart, parseData } from '~/slides/chart'
import { useI18n } from '~/composables/useI18n'

/**
 * Graphique d'une diapositive (ADR 0023, #501) : SVG écrit à la main (barres, lignes, secteurs), couleurs de la
 * palette du thème, texte aux couleurs du thème. Aucune animation. Lecteurs d'écran : titre, puis résumé des données.
 */
const props = defineProps<{ el: SlideElement }>()
const { t } = useI18n()

const kind = computed(() => (isChartKind(props.el.props.chart) ? props.el.props.chart : 'bar'))
const data = computed(() => parseData(props.el.props.data))
const title = computed(() => (typeof props.el.props.title === 'string' ? props.el.props.title.trim() : ''))
const W = computed(() => Math.max(40, props.el.w))
const H = computed(() => Math.max(40, props.el.h))
const L = computed(() => layoutChart(kind.value, data.value, W.value, H.value, title.value))
const empty = computed(() => !data.value.categories.length || !data.value.series.length)
const name = computed(() => chartLabel(props.el) || t(`slides.chart.kind.${kind.value}`))
const summary = computed(() => {
  const d = data.value
  if (empty.value) return t('slides.chart.empty')
  const head = t('slides.chart.summary', { kind: t(`slides.chart.kind.${kind.value}`), n: d.categories.length, m: kind.value === 'pie' ? 1 : d.series.length })
  return `${head} ${chartRows(kind.value, d).join('. ')}.`
})
const uid = computed(() => `ch-${props.el.id}`)
const sw = computed(() => Math.max(2, L.value.font * 0.18))
const poly = (pts: { x: number; y: number }[]) => pts.map((p) => `${p.x},${p.y}`).join(' ')
</script>

<template>
  <svg class="sc" :viewBox="`0 0 ${W} ${H}`" role="img" :aria-labelledby="`${uid}-t`" :aria-describedby="`${uid}-d`" :data-chart="kind" preserveAspectRatio="xMidYMid meet">
    <title :id="`${uid}-t`">{{ name }}</title>
    <desc :id="`${uid}-d`">{{ summary }}</desc>
    <g aria-hidden="true" :font-size="L.font">
      <text v-if="L.title" class="sc-title" :x="L.title.x" :y="L.title.y" text-anchor="middle" :font-size="L.font * 1.2" font-weight="600">{{ L.title.text }}</text>
      <text v-if="empty" class="sc-label" :x="W / 2" :y="H / 2" text-anchor="middle">{{ t('slides.chart.empty') }}</text>
      <template v-else-if="kind === 'pie'">
        <path v-for="s in L.slices" :key="s.cat" :d="s.d" :fill="chartColor(s.cat)" class="sc-slice" :stroke-width="sw / 2" />
      </template>
      <template v-else>
        <g class="sc-grid">
          <line v-for="tk in L.ticks" :key="tk.value" :x1="L.plot.x" :x2="L.plot.x + L.plot.w" :y1="tk.y" :y2="tk.y" :class="{ zero: tk.value === 0 }" />
        </g>
        <text v-for="tk in L.ticks" :key="`t${tk.value}`" class="sc-label" :x="L.plot.x - L.font * 0.5" :y="tk.y + L.font * 0.35" text-anchor="end">{{ tk.text }}</text>
        <text v-for="(c, i) in L.catLabels" :key="`c${i}`" class="sc-label" :x="c.x" :y="c.y" text-anchor="middle">{{ c.text }}</text>
        <template v-if="kind === 'bar'">
          <rect v-for="b in L.bars" :key="`${b.series}:${b.cat}`" :x="b.x" :y="b.y" :width="b.w" :height="b.h" :fill="chartColor(b.series)" class="sc-bar" rx="2" />
        </template>
        <template v-else>
          <g v-for="l in L.lines" :key="l.series" :color="chartColor(l.series)">
            <polyline :points="poly(l.points)" fill="none" stroke="currentColor" :stroke-width="sw" stroke-linejoin="round" stroke-linecap="round" />
            <circle v-for="(p, i) in l.points" :key="i" :cx="p.x" :cy="p.y" :r="sw * 1.4" fill="currentColor" class="sc-dot" />
          </g>
        </template>
      </template>
      <g v-for="(it, i) in L.legend" :key="`g${i}`">
        <rect :x="it.x" :y="it.y - L.font * 0.5" :width="L.font" :height="L.font" rx="3" :fill="chartColor(it.color)" class="sc-key" />
        <text class="sc-label" :x="it.x + L.font * 1.5" :y="it.y + L.font * 0.35">{{ it.text }}</text>
      </g>
    </g>
  </svg>
</template>

<style scoped>
.sc { width: 100%; height: 100%; display: block; overflow: visible; color: var(--text); font-family: inherit; }
.sc text { fill: var(--text); }
.sc .sc-label { fill: var(--text-2); }
.sc-grid line { stroke: var(--border); stroke-width: 1.5; }
.sc-grid line.zero { stroke: var(--border-strong); stroke-width: 2; }
.sc-slice { stroke: var(--bg-elevated); }
.sc-dot { stroke: var(--bg-elevated); stroke-width: 2; }
</style>
