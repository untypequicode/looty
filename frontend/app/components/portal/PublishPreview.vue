<script setup lang="ts">
import { CloudOff, RefreshCw, TriangleAlert } from 'lucide-vue-next'
import type { Portal, PortalPreview } from '~/composables/usePortal'
import { useI18n } from '~/composables/useI18n'

/**
 * Aperçu de publication (GLOSSARY) : ce qui change, ce qui sera exposé, ce qui est laissé de côté, avec des cases à
 * décocher. Le même dans le portail et dans l'accord de publication d'un client MCP (ADR 0028).
 */
const props = defineProps<{ portal: Portal; preview: (exclude: string[]) => Promise<PortalPreview> }>()
/** Ce qui est montré et peut être publié tel quel ; `null` tant que rien n'est prêt. */
const shown = defineModel<{ exclude: string[]; digest: string } | null>('shown', { default: null })
const { t } = useI18n()
const data = ref<PortalPreview | null>(null)
const failed = ref(false)
const excluded = ref(new Set<string>())
const loading = ref(false)
const all = ref(false)
let seq = 0

const first = computed(() => props.portal.version === null)
const count = computed(() => (data.value?.counts.new ?? 0) + (data.value?.counts.changed ?? 0) + (data.value?.counts.unchanged ?? 0) + (data.value?.counts.kept ?? 0))
const unchanged = computed(() => data.value?.counts.unchanged ?? 0)
const rows = computed(() => all.value || first.value || (data.value?.counts.new ?? 0) + (data.value?.counts.changed ?? 0) + (data.value?.counts.kept ?? 0) + (data.value?.counts.left_out ?? 0) > 0)

async function refresh() {
  const n = ++seq
  loading.value = true
  failed.value = false
  shown.value = null
  const exclude = [...excluded.value]
  try {
    const r = await props.preview(exclude)
    if (n !== seq) return
    data.value = r
    // Rien n'a changé, mais le portail est hors ligne : publier le remet en ligne.
    const useless = !r.changes && props.portal.online
    if (!r.blockers.length && !useless) shown.value = { exclude, digest: r.digest }
  } catch { if (n === seq) { failed.value = true; data.value = null } } finally { if (n === seq) loading.value = false }
}
function toggle(key: string) {
  const next = new Set(excluded.value)
  if (!next.delete(key)) next.add(key)
  excluded.value = next
  void refresh()
}
onMounted(refresh)
defineExpose({ refresh })
</script>

<template>
  <div class="pd" :aria-busy="loading">
    <p class="pd-who">{{ t(`portal.publishing.who.${portal.access.mode}`) }}</p>
    <div v-if="failed" class="pd-alert"><TriangleAlert :size="16" /><span>{{ t('portal.publishing.failed') }}</span><UiButton size="sm" :icon="RefreshCw" @click="refresh">{{ t('portal.publishing.retry') }}</UiButton></div>
    <div v-else-if="!data" class="pd-wait"><UiSpinner /> {{ t('portal.publishing.checking') }}</div>
    <template v-else>
      <div v-for="b in data.blockers" :key="b" class="pd-alert" role="alert"><TriangleAlert :size="16" /><span>{{ t(`portal.publishing.blockers.${b}`) }}</span></div>
      <p v-if="!first && !portal.online" class="pd-alert"><CloudOff :size="16" /><span>{{ t('portal.publishing.offline') }}</span></p>
      <p v-if="first && count" class="pd-sum">{{ t('portal.publishing.first', { count }) }}</p>
      <p v-else-if="!data.changes" class="pd-sum">{{ t('portal.publishing.nothing') }}</p>
      <p v-else-if="data.site_changed && !first" class="pd-sum">{{ t('portal.publishing.site') }}</p>
      <ul v-if="rows" class="pd-list" :class="{ dim: loading }" data-testid="portal-preview">
        <PortalPreviewRow v-for="e in data.entries" :key="e.key" :entry="e" :excluded="excluded" :all="all || first" @toggle="toggle" />
      </ul>
      <div v-if="data.removed.length" class="pd-gone">
        <h3>{{ t('portal.publishing.removed') }}</h3>
        <ul><li v-for="r in data.removed" :key="r.key">{{ r.title || t('portal.row.unreadable') }}</li></ul>
      </div>
      <button v-if="!first && !all && unchanged" type="button" class="pd-more" @click="all = true">{{ t('portal.publishing.showUnchanged', { count: unchanged }) }}</button>
      <p v-if="rows && !first" class="pd-hint">{{ t('portal.publishing.untick') }}</p>
    </template>
  </div>
</template>

<style scoped>
.pd { display: flex; flex-direction: column; gap: 14px; }
.pd p { margin: 0; }
.pd-who { font-size: var(--fs-lg); color: var(--text); }
.pd-sum { font-weight: 600; font-size: var(--fs-lg); }
.pd-hint { color: var(--text-2); font-size: var(--fs-sm); }
.pd-wait { display: flex; align-items: center; gap: 10px; padding: 24px 0; color: var(--text-2); }
.pd-alert { display: flex; align-items: center; gap: 10px; padding: 10px 14px; border-radius: var(--r-md); background: var(--orange-soft); color: var(--text); }
.pd-alert > svg { flex: none; }
.pd-alert span { flex: 1; }
.pd-list { list-style: none; margin: 0; padding: 0; max-height: 46vh; overflow-y: auto; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); }
.pd-list.dim { opacity: .6; }
.pd-gone h3 { margin: 0 0 4px; font-size: var(--fs-md); font-weight: 600; }
.pd-gone ul { margin: 0; padding-left: 18px; color: var(--text-2); }
.pd-more { align-self: flex-start; color: var(--accent-text); font-weight: 500; text-decoration: underline; text-underline-offset: 3px; border-radius: var(--r-xs); }
.pd-more:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
</style>
