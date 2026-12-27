<script setup lang="ts">
import { HardDrive } from 'lucide-vue-next'
import type { PortalItem } from '~/composables/usePortalSite'
import { isCardKind, type StudyCorrection, type StudySet } from '~/composables/useStudy'
import { STUDY_BACKEND, addResult, nextReview, progressKey, readProgress, type LocalProgress, type StudyBackend } from '~/utils/studyLocal'
import { correctOffline } from '~/utils/portalOffline'
import { useI18n } from '~/composables/useI18n'

/** Entraînement d'un portail : mêmes écrans que dans l'espace, progression gardée dans ce navigateur seulement. */
const props = defineProps<{ item: PortalItem; base: string }>()
const { t, relativeTime } = useI18n()
const key = computed(() => progressKey(props.item.key))
const load = (): LocalProgress => { try { return readProgress(localStorage.getItem(key.value)) } catch { return readProgress(null) } }
const progress = ref(load())
watch(key, () => { progress.value = load() })
function save(p: LocalProgress) {
  progress.value = p
  try { localStorage.setItem(key.value, JSON.stringify(p)) } catch { /* stockage indisponible : gardé le temps de la visite */ }
}
provide<StudyBackend>(STUDY_BACKEND, {
  cards: () => Object.entries(progress.value.cards).map(([item_id, c]) => ({ item_id, ...c })),
  review: (id, rating) => save({ ...progress.value, cards: { ...progress.value.cards, [id]: nextReview(progress.value.cards[id], rating) } }),
  submit: async (answers) => {
    const at = `${props.base}/items/${encodeURIComponent(props.item.key)}`
    const r = await fetch(`${at}/check`, { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ answers }) }).catch(() => null)
    let c: { score: number; max_score: number; correction: StudyCorrection[] }
    if (r?.ok) c = await r.json()
    else {
      // Hors ligne : les réponses attendues sont dans la copie du portail, s'il y en a une.
      const kept = await fetch(`${at}/answers`, { credentials: 'same-origin' }).catch(() => null)
      if (!kept?.ok) throw new Error(String(r?.status ?? 'offline'))
      c = correctOffline(((await kept.json()) as typeof c).correction, Object.fromEntries((props.item.items ?? []).map((i) => [i.id ?? '', i.type])), answers)
    }
    if (c.max_score) save(addResult(progress.value, { at: new Date().toISOString(), score: c.score, max: c.max_score }))
    return c
  },
})
const set = computed(() => ({ id: props.item.key, title: props.item.title, kind: props.item.kind, items: props.item.items ?? [], can_edit: false }) as unknown as StudySet)
const last = computed(() => progress.value.results[0] ?? null)
const note = computed(() => [t('portal.study.private'), last.value && t('portal.study.last', { score: last.value.score, max: last.value.max, time: relativeTime(last.value.at) })].filter(Boolean).join(' '))
</script>

<template>
  <div class="sy">
    <p class="sy-note"><HardDrive :size="14" aria-hidden="true" /> <span>{{ note }}</span></p>
    <p v-if="!set.items.length">{{ t('study.noItems') }}</p>
    <StudySummary v-else-if="set.kind === 'summary'" :set="set" />
    <StudyCards v-else-if="isCardKind(set.kind)" :set="set" />
    <StudyPlayer v-else :set="set" />
  </div>
</template>

<style scoped>
.sy-note { display: flex; align-items: flex-start; gap: 8px; margin: 0 0 24px; color: var(--text-2); font-size: var(--fs-md); line-height: 1.5; }
.sy-note svg { flex: none; margin-top: 3px; }
</style>
