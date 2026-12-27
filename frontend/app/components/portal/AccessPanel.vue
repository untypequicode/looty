<script setup lang="ts">
import { Copy, ExternalLink, Power, PowerOff, RefreshCw } from 'lucide-vue-next'
import type { Portal } from '~/composables/usePortal'
import { confirmDialog } from '~/composables/useConfirm'
import { toast } from '~/composables/useToast'
import { useI18n } from '~/composables/useI18n'

/** Qui peut ouvrir le portail : son adresse, et la coupure immédiate. */
const props = defineProps<{ portal: Portal; renew: () => Promise<unknown>; cut: () => Promise<unknown>; resume: () => Promise<unknown> }>()
const { t } = useI18n()
const busy = ref<string | null>(null)
async function run(name: string, f: () => Promise<unknown>, done: string) {
  busy.value = name
  try { await f(); toast.success(t(done)) } catch { /* message déjà montré */ } finally { busy.value = null }
}
function copy() { void navigator.clipboard.writeText(props.portal.url!); toast.success(t('common.linkCopied')) }
async function onRenew() {
  if (await confirmDialog({ title: t('portal.access.renewTitle'), message: t('portal.access.renewMessage'), confirmLabel: t('portal.access.renew'), danger: true })) await run('renew', props.renew, 'portal.access.renewed')
}
async function onCut() {
  if (await confirmDialog({ title: t('portal.access.cutTitle'), message: t('portal.access.cutMessage'), confirmLabel: t('portal.access.cut'), danger: true })) await run('cut', props.cut, 'portal.access.cutDone')
}
const canResume = computed(() => !props.portal.online && props.portal.version !== null && !props.portal.must_publish && !props.portal.personal)
</script>

<template>
  <div class="ac">
    <p v-if="!portal.can_publish" class="ac-note">{{ t('portal.access.noRight') }}</p>
    <section v-if="portal.url">
      <h2>{{ t('portal.access.address') }}</h2>
      <p>{{ t(portal.version === null ? 'portal.access.addressAfter' : 'portal.access.addressHint') }}</p>
      <div class="ac-url"><code>{{ portal.url }}</code><UiButton size="sm" variant="ghost" :icon="Copy" :aria-label="t('portal.copy')" @click="copy" /><UiButton v-if="portal.online" size="sm" variant="ghost" :icon="ExternalLink" :to="portal.url" target="_blank" external :aria-label="t('portal.open')" /></div>
      <UiButton v-if="portal.can_publish" :icon="RefreshCw" :loading="busy === 'renew'" @click="onRenew">{{ t('portal.access.renew') }}</UiButton>
    </section>
    <section v-if="portal.online && portal.can_cut">
      <h2>{{ t('portal.access.cut') }}</h2>
      <p>{{ t('portal.access.cutHint') }}</p>
      <UiButton variant="danger" :icon="PowerOff" :loading="busy === 'cut'" @click="onCut">{{ t('portal.access.cut') }}</UiButton>
    </section>
    <section v-else-if="canResume && portal.can_publish">
      <h2>{{ t('portal.access.resume') }}</h2>
      <p>{{ t('portal.access.resumeHint') }}</p>
      <UiButton :icon="Power" :loading="busy === 'resume'" @click="run('resume', resume, 'portal.access.resumed')">{{ t('portal.access.resume') }}</UiButton>
    </section>
  </div>
</template>

<style scoped>
.ac { display: flex; flex-direction: column; gap: 36px; }
.ac h2 { margin: 0; font-size: 15px; font-weight: 600; }
.ac p { margin: 2px 0 12px; color: var(--text-2); max-width: 65ch; }
.ac .ac-note { margin: 0; }
.ac-url { display: flex; align-items: center; gap: 4px; max-width: 620px; margin-bottom: 12px; padding: 4px 4px 4px 12px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); }
.ac-url code { flex: 1; min-width: 0; padding: 4px 0; overflow-wrap: anywhere; font-family: var(--font-mono); font-size: var(--fs-sm); }
</style>
