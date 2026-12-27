<script setup lang="ts">
import { CircleCheck, Copy, ExternalLink } from 'lucide-vue-next'
import type { Portal, PortalPreview } from '~/composables/usePortal'
import { toast } from '~/composables/useToast'
import { useI18n } from '~/composables/useI18n'

/** Publier : l'aperçu de publication, puis l'adresse. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{
  portal: Portal
  preview: (exclude: string[]) => Promise<PortalPreview>
  publish: (exclude: string[], digest: string) => Promise<{ version: number; url: string }>
}>()
const { t } = useI18n()
const body = useTemplateRef<{ refresh: () => Promise<void> }>('body')
const shown = ref<{ exclude: string[]; digest: string } | null>(null)
const busy = ref(false)
const done = ref<string | null>(null)
watch(open, (v) => { if (v) { shown.value = null; done.value = null } })

async function submit() {
  if (!shown.value) return
  busy.value = true
  try { done.value = (await props.publish(shown.value.exclude, shown.value.digest)).url } catch { await body.value?.refresh() } finally { busy.value = false }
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
    <PortalPublishPreview v-else ref="body" v-model:shown="shown" :portal="portal" :preview="preview" />
    <template #footer>
      <template v-if="done">
        <UiButton variant="ghost" @click="open = false">{{ t('common.close') }}</UiButton>
        <UiButton variant="primary" :icon="ExternalLink" :to="done" target="_blank" external>{{ t('portal.open') }}</UiButton>
      </template>
      <template v-else>
        <UiButton variant="ghost" @click="open = false">{{ t('common.cancel') }}</UiButton>
        <UiButton variant="primary" :disabled="!shown" :loading="busy" data-testid="portal-publish-confirm" @click="submit">{{ t('portal.publishing.submit') }}</UiButton>
      </template>
    </template>
  </UiDialog>
</template>

<style scoped>
.pd-done { display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 8px 0 12px; text-align: center; }
.pd-done > svg { color: var(--green); }
.pd-done h2 { margin: 6px 0 0; font-family: var(--font-display); font-size: 20px; font-weight: 600; }
.pd-done p { margin: 0; color: var(--text-2); text-wrap: balance; }
.pd-url { display: flex; align-items: center; gap: 8px; width: 100%; margin-top: 14px; padding: 6px 6px 6px 12px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); }
.pd-url code { flex: 1; min-width: 0; overflow-wrap: anywhere; text-align: left; font-family: var(--font-mono); font-size: var(--fs-sm); }
</style>
