<script setup lang="ts">
import { CircleCheck, Copy, ExternalLink, RefreshCw, TriangleAlert } from 'lucide-vue-next'
import type { Portal, PortalPreview } from '~/composables/usePortal'
import { toast } from '~/composables/useToast'
import { useI18n } from '~/composables/useI18n'

/** Aperçu de publication (GLOSSARY) : ce qui change, ce qui sera exposé, ce qui est laissé de côté ; puis l'adresse. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{
  portal: Portal
  preview: (exclude: string[]) => Promise<PortalPreview>
  publish: (exclude: string[], digest: string) => Promise<{ version: number; url: string }>
}>()
const { t } = useI18n()
const data = ref<PortalPreview | null>(null)
const failed = ref(false)
const excluded = ref(new Set<string>())
const loading = ref(false)
const busy = ref(false)
const all = ref(false)
const done = ref<string | null>(null)
let seq = 0

async function refresh() {
  const n = ++seq
  loading.value = true
  failed.value = false
  try {
    const r = await props.preview([...excluded.value])
    if (n === seq) data.value = r
  } catch { if (n === seq) { failed.value = true; data.value = null } } finally { if (n === seq) loading.value = false }
}
watch(open, (v) => { if (v) { data.value = null; done.value = null; excluded.value = new Set(); all.value = false; void refresh() } })
function toggle(key: string) {
  const next = new Set(excluded.value)
  if (!next.delete(key)) next.add(key)
  excluded.value = next
  void refresh()
}
const first = computed(() => props.portal.version === null)
const count = computed(() => (data.value?.counts.new ?? 0) + (data.value?.counts.changed ?? 0) + (data.value?.counts.unchanged ?? 0) + (data.value?.counts.kept ?? 0))
const unchanged = computed(() => data.value?.counts.unchanged ?? 0)
/** Rien n'a changé, mais le portail est hors ligne : publier le remet en ligne. */
const useless = computed(() => !!data.value && !data.value.changes && props.portal.online)
const rows = computed(() => all.value || first.value || (data.value?.counts.new ?? 0) + (data.value?.counts.changed ?? 0) + (data.value?.counts.kept ?? 0) + (data.value?.counts.left_out ?? 0) > 0)

async function submit() {
  if (!data.value) return
  busy.value = true
  try { done.value = (await props.publish([...excluded.value], data.value.digest)).url } catch { await refresh() } finally { busy.value = false }
}
function copy() { void navigator.clipboard.writeText(done.value!); toast.success(t('common.linkCopied')) }
</script>

<template>
  <UiDialog v-model:open="open" :title="done ? undefined : t('portal.publishing.title')" :width="620">
    <div v-if="done" class="pd-done">
      <CircleCheck :size="34" :stroke-width="1.6" aria-hidden="true" />
      <h2>{{ t('portal.publishing.done') }}</h2>
      <p>{{ t('portal.publishing.doneHint') }}</p>
      <div class="pd-url"><code>{{ done }}</code><UiButton :icon="Copy" @click="copy">{{ t('common.copy') }}</UiButton></div>
    </div>
    <div v-else class="pd" :aria-busy="loading">
      <p class="pd-who">{{ t(`portal.publishing.who.${portal.access.mode}`) }}</p>
      <div v-if="failed" class="pd-alert"><TriangleAlert :size="16" /><span>{{ t('portal.publishing.failed') }}</span><UiButton size="sm" :icon="RefreshCw" @click="refresh">{{ t('portal.publishing.retry') }}</UiButton></div>
      <div v-else-if="!data" class="pd-wait"><UiSpinner /> {{ t('portal.publishing.checking') }}</div>
      <template v-else>
        <div v-for="b in data.blockers" :key="b" class="pd-alert" role="alert"><TriangleAlert :size="16" /><span>{{ t(`portal.publishing.blockers.${b}`) }}</span></div>
        <p v-if="first && count" class="pd-sum">{{ t('portal.publishing.first', { count }) }}</p>
        <p v-else-if="!data.changes" class="pd-sum">{{ t('portal.publishing.nothing') }}</p>
        <p v-else-if="data.site_changed && !first" class="pd-sum">{{ t('portal.publishing.site') }}</p>
        <ul v-if="rows" class="pd-list" :class="{ dim: loading }" data-testid="portal-preview">
          <PortalPreviewRow v-for="e in data.entries" :key="e.key" :entry="e" :excluded="excluded" :all="all || first" @toggle="toggle" />
        </ul>
        <div v-if="data.removed.length" class="pd-gone">
          <h3>{{ t('portal.publishing.removed') }}</h3>
          <ul><li v-for="r in data.removed" :key="r.key">{{ r.title || t('docs.untitled') }}</li></ul>
        </div>
        <button v-if="!first && !all && unchanged" type="button" class="pd-more" @click="all = true">{{ t('portal.publishing.showUnchanged', { count: unchanged }) }}</button>
        <p v-if="rows && !first" class="pd-hint">{{ t('portal.publishing.untick') }}</p>
      </template>
    </div>
    <template #footer>
      <template v-if="done">
        <UiButton variant="ghost" @click="open = false">{{ t('common.close') }}</UiButton>
        <UiButton variant="primary" :icon="ExternalLink" :to="done" target="_blank" external>{{ t('portal.open') }}</UiButton>
      </template>
      <template v-else>
        <UiButton variant="ghost" @click="open = false">{{ t('common.cancel') }}</UiButton>
        <UiButton variant="primary" :disabled="!data || loading || !!data.blockers.length || useless" :loading="busy" data-testid="portal-publish-confirm" @click="submit">{{ t('portal.publishing.submit') }}</UiButton>
      </template>
    </template>
  </UiDialog>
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
.pd-done { display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 8px 0 12px; text-align: center; }
.pd-done > svg { color: var(--green); }
.pd-done h2 { margin: 6px 0 0; font-family: var(--font-display); font-size: 20px; font-weight: 600; }
.pd-done p { margin: 0; color: var(--text-2); text-wrap: balance; }
.pd-url { display: flex; align-items: center; gap: 8px; width: 100%; margin-top: 14px; padding: 6px 6px 6px 12px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); }
.pd-url code { flex: 1; min-width: 0; overflow-wrap: anywhere; text-align: left; font-family: var(--font-mono); font-size: var(--fs-sm); }
</style>
