<script setup lang="ts">
import { diagramStyleSettings } from '~/editor/diagramStyles'
import { workspacePreamble } from '~/editor/mathScope'
import { CloudOff, Download, FileArchive, RefreshCw, Trash2 } from 'lucide-vue-next'
import type { PortalItem, PortalSite } from '~/composables/usePortalSite'
import type { StudyCorrection } from '~/composables/useStudy'
import { forgetOffline, keepOffline, keptMeta, offlineSupported, type CopyFiles, type CopyMeta } from '~/utils/portalOffline'
import { readingOrder } from '~/utils/portalNav'
import { fileSize } from '~/composables/useProjects'
import { toast } from '~/composables/useToast'
import { useI18n } from '~/composables/useI18n'

/** Garder une copie du portail : une archive à télécharger, ou une lecture hors ligne dans ce navigateur. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ site: PortalSite; base: string }>()
const { t, formatDateTime } = useI18n()
const ctx = getCurrentInstance()!.appContext
const code = computed(() => decodeURIComponent(props.base.split('/').pop() ?? ''))
const kept = ref<CopyMeta | null>(null)
const size = ref<number | null>(null)
const busy = ref<'zip' | 'offline' | null>(null)
const progress = ref(0)
const failed = ref<'zip' | 'offline' | null>(null)
const supported = ref(false)

const source = () => ({ code: code.value, base: props.base, stamp: props.site.stamp ?? '', closes_at: props.site.closes_at ?? null, items: readingOrder(props.site.nav).map((e) => ({ key: e.key, type: e.type })) })
async function run(what: 'zip' | 'offline', f: () => Promise<void>) {
  busy.value = what
  failed.value = null
  progress.value = 0
  try { await f() } catch (e) { console.error(e); failed.value = what } finally { busy.value = null }
}
const keep = () => run('offline', async () => { kept.value = await keepOffline(source(), (p) => { progress.value = p }); toast.success(t('portal.keep.kept')) })
const zip = () => run('zip', async () => {
  const { portalZip } = await import('~/editor/portalZip')
  // Chaque document est rendu avec ses réglages : ceux du document ouvert reviennent ensuite.
  const open = { preamble: workspacePreamble.value, styles: diagramStyleSettings.value }
  const { blob, name } = await portalZip({
    site: props.site, base: props.base, ctx, onProgress: (p) => { progress.value = p },
    // `copy=1` : remplir une archive n'est pas une lecture.
    item: async (key) => {
      const r = await fetch(`${props.base}/items/${key}?copy=1`, { credentials: 'same-origin' })
      if (!r.ok) throw new Error(String(r.status))
      return (await r.json()) as PortalItem
    },
    answers: async (key) => {
      const r = await fetch(`${props.base}/items/${key}/check`, { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: '{"answers":{}}' })
      return r.ok ? ((await r.json()) as { correction: StudyCorrection[] }).correction : []
    },
  }).finally(() => { workspacePreamble.value = open.preamble; diagramStyleSettings.value = open.styles })
  const { downloadBlob } = await import('~/slides/exportImage')
  downloadBlob(blob, name)
})
async function forget() { await forgetOffline(code.value); kept.value = null }

// La copie suit le portail : remise à jour en arrière-plan quand il a changé, effacée s'il ne le permet plus.
onMounted(async () => {
  supported.value = offlineSupported()
  kept.value = await keptMeta(code.value)
  if (!kept.value) return
  if (!props.site.copies) return forget()
  const manifest = await fetch('/asset-manifest.json').then((r) => r.json() as Promise<{ version: string }>).catch(() => null)
  if (kept.value.stamp !== props.site.stamp || kept.value.closes_at !== (props.site.closes_at ?? null) || (manifest && manifest.version !== kept.value.app)) kept.value = await keepOffline(source()).catch(() => kept.value)
})
watch(open, async (v) => {
  if (v && size.value === null) size.value = await fetch(`${props.base}/copy`, { credentials: 'same-origin' }).then(async (r) => (r.ok ? ((await r.json()) as CopyFiles).size : null)).catch(() => null)
})
</script>

<template>
  <UiDialog v-model:open="open" :title="t('portal.keep.open')" :width="520" :closable="!busy">
    <div class="cp">
      <section>
        <FileArchive :size="20" aria-hidden="true" />
        <div>
          <h3>{{ t('portal.keep.zip') }}</h3>
          <p>{{ t('portal.keep.zipHint') }}<template v-if="size"> {{ t('portal.keep.size', { size: fileSize(size) }) }}</template></p>
          <p v-if="failed === 'zip'" class="cp-bad" role="alert">{{ t('portal.keep.failed') }}</p>
          <UiButton :icon="Download" :loading="busy === 'zip'" :disabled="!!busy" data-testid="portal-zip" @click="zip">{{ t('portal.keep.zipDo') }}</UiButton>
          <div v-if="busy === 'zip'" class="cp-bar" role="progressbar" :aria-valuenow="Math.round(progress * 100)" aria-valuemin="0" aria-valuemax="100"><i :style="{ width: `${progress * 100}%` }" /></div>
        </div>
      </section>
      <section v-if="supported">
        <CloudOff :size="20" aria-hidden="true" />
        <div>
          <h3>{{ t('portal.keep.offline') }}</h3>
          <p>{{ kept ? t('portal.keep.keptSince', { date: formatDateTime(kept.at) }) : t('portal.keep.offlineHint') }}</p>
          <p v-if="failed === 'offline'" class="cp-bad" role="alert">{{ t('portal.keep.failed') }}</p>
          <div class="cp-do">
            <UiButton :icon="kept ? RefreshCw : CloudOff" :loading="busy === 'offline'" :disabled="!!busy" data-testid="portal-offline" @click="keep">{{ t(kept ? 'portal.keep.refresh' : 'portal.keep.offlineDo') }}</UiButton>
            <UiButton v-if="kept" variant="ghost" :icon="Trash2" :disabled="!!busy" @click="forget">{{ t('portal.keep.forget') }}</UiButton>
          </div>
          <div v-if="busy === 'offline'" class="cp-bar" role="progressbar" :aria-valuenow="Math.round(progress * 100)" aria-valuemin="0" aria-valuemax="100"><i :style="{ width: `${progress * 100}%` }" /></div>
        </div>
      </section>
    </div>
  </UiDialog>
</template>

<style scoped>
.cp section { display: flex; gap: 14px; padding: 16px 0; }
.cp section:first-child { padding-top: 4px; }
.cp section + section { border-top: 1px solid var(--border); }
.cp section > svg { flex: none; margin-top: 1px; color: var(--text-2); }
.cp section > div { flex: 1; min-width: 0; }
.cp h3 { margin: 0; font-size: var(--fs-lg); font-weight: 600; }
.cp p { margin: 3px 0 12px; color: var(--text-2); line-height: 1.5; }
.cp .cp-bad { color: var(--red); }
.cp-do { display: flex; flex-wrap: wrap; gap: 8px; }
.cp-bar { height: 4px; margin-top: 12px; border-radius: 2px; background: var(--bg-active); overflow: hidden; }
.cp-bar i { display: block; height: 100%; background: var(--accent); }
</style>
