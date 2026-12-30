<script setup lang="ts">
import { useQuery } from '@tanstack/vue-query'
import { portalKeys, type Portal, type PortalVisits } from '~/composables/usePortal'
import { api } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'

/** Visites du portail : arrivées par jour et documents les plus lus. Rien n'est su des visiteurs. */
const props = defineProps<{ wsId: string; portal: Portal }>()
const { t, formatDate } = useI18n()
const RANGES = ['7', '30', '90', '365'] as const
const days = ref<(typeof RANGES)[number]>('30')
const { data, isError, refetch } = useQuery({
  queryKey: computed(() => [...portalKeys.one(props.wsId, props.portal.id), 'visits', days.value]),
  queryFn: () => api<PortalVisits>(`/api/workspaces/${props.wsId}/portals/${props.portal.id}/visits?days=${days.value}`, { silent: true }),
  placeholderData: (old: PortalVisits | undefined) => old,
})
/** Une année ne tient pas en barres d'un jour : regroupée par semaine. */
const bars = computed(() => {
  const list = data.value?.days ?? []
  const by = list.length > 100 ? 7 : 1
  const out: { day: string; end: string; visits: number; reads: number }[] = []
  for (let i = list.length; i > 0; i -= by) {
    const part = list.slice(Math.max(0, i - by), i)
    out.unshift({ day: part[0]!.day, end: part.at(-1)!.day, visits: part.reduce((n, d) => n + d.visits, 0), reads: part.reduce((n, d) => n + d.reads, 0) })
  }
  return out
})
const max = computed(() => Math.max(1, ...bars.value.map((b) => b.visits)))
const short = (d: string) => formatDate(`${d}T12:00:00`, { day: 'numeric', month: 'short' })
const label = (b: { day: string; end: string; visits: number; reads: number }) => `${b.day === b.end ? short(b.day) : `${short(b.day)} – ${short(b.end)}`} : ${t('portal.visits.count', { count: b.visits })}, ${t('portal.visits.readCount', { count: b.reads })}`
const hover = ref<number | null>(null)
const most = computed(() => Math.max(1, ...(data.value?.top ?? []).map((x) => x.count)))
</script>

<template>
  <div class="vi">
    <p class="vi-hint">{{ t('portal.visits.hint') }}</p>
    <UiSegmented v-model="days" :options="RANGES.map((n) => ({ value: n, label: t(`portal.visits.ranges.${n}`) }))" />
    <UiEmpty v-if="isError" :title="t('portal.visits.failed')"><UiButton @click="refetch()">{{ t('portal.publishing.retry') }}</UiButton></UiEmpty>
    <div v-else-if="!data" class="skeleton" style="height: 220px" />
    <template v-else>
      <p class="vi-sum"><b>{{ t('portal.visits.count', { count: data.visits }) }}</b>, {{ t('portal.visits.readCount', { count: data.reads }) }}</p>
      <figure v-if="data.visits" class="vi-fig">
        <figcaption>{{ hover === null ? t(bars.length === data.days.length ? 'portal.visits.perDay' : 'portal.visits.perWeek') : label(bars[hover]!) }}</figcaption>
        <div class="vi-plot">
          <span class="vi-max" aria-hidden="true">{{ max }}</span>
          <ol class="vi-bars" @pointerleave="hover = null">
            <li v-for="(b, i) in bars" :key="b.day" :class="{ on: hover === i }" :aria-label="label(b)" @pointerenter="hover = i" @click="hover = i"><i :style="{ height: `${(b.visits / max) * 100}%` }" /></li>
          </ol>
        </div>
        <div class="vi-axis" aria-hidden="true"><span>{{ short(bars[0]!.day) }}</span><span>{{ short(bars.at(-1)!.end) }}</span></div>
      </figure>
      <section v-if="data.top.length">
        <h2>{{ t('portal.visits.top') }}</h2>
        <ol class="vi-top">
          <li v-for="x in data.top" :key="x.key"><i :style="{ width: `${(x.count / most) * 100}%` }" /><span>{{ x.title || t(x.unreadable ? 'portal.row.unreadable' : 'portal.visits.gone') }}</span><b>{{ x.count }}</b></li>
        </ol>
      </section>
      <p v-if="!data.visits && !data.reads" class="vi-none">{{ t('portal.visits.none') }}</p>
    </template>
  </div>
</template>

<style scoped>
.vi { display: flex; flex-direction: column; align-items: flex-start; gap: 18px; }
.vi > * { max-width: 100%; }
.vi p { margin: 0; }
.vi-hint, .vi-none { color: var(--text-2); max-width: 65ch !important; }
.vi-sum b { font-weight: 600; }
.vi-fig { width: 100%; margin: 0; }
.vi-fig figcaption { min-height: 20px; margin-bottom: 8px; color: var(--text-2); font-size: var(--fs-sm); }
.vi-plot { position: relative; height: 168px; padding-left: 34px; }
.vi-max { position: absolute; left: 0; top: -7px; width: 28px; text-align: right; color: var(--text-2); font-size: var(--fs-sm); font-variant-numeric: tabular-nums; }
.vi-bars { display: flex; align-items: flex-end; height: 100%; margin: 0; padding: 0; list-style: none; border-top: 1px dashed var(--border); border-bottom: 1px solid var(--border-strong); }
.vi-bars li { flex: 1; min-width: 0; height: 100%; display: flex; align-items: flex-end; padding: 0 1px; }
.vi-bars i { display: block; width: 100%; border-radius: 2px 2px 0 0; background: var(--accent); }
.vi-bars li.on { background: var(--bg-hover); }
.vi-axis { display: flex; justify-content: space-between; margin: 6px 0 0 34px; color: var(--text-2); font-size: var(--fs-sm); }
.vi section { width: 100%; }
.vi h2 { margin: 6px 0 10px; font-size: 15px; font-weight: 600; }
.vi-top { margin: 0; padding: 0; list-style: none; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); overflow: hidden; }
.vi-top li { position: relative; display: flex; align-items: center; gap: 12px; min-height: 40px; padding: 6px 14px; }
.vi-top li + li { border-top: 1px solid var(--border); }
.vi-top i { position: absolute; inset: 0 auto 0 0; background: var(--accent-soft); }
.vi-top span { position: relative; flex: 1; min-width: 0; overflow-wrap: anywhere; }
.vi-top b { position: relative; font-weight: 600; font-variant-numeric: tabular-nums; }
</style>
