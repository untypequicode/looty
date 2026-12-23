<script setup lang="ts">
import { BellRing, Check } from 'lucide-vue-next'
import { useI18n } from '~/composables/useI18n'
import { useUpdateCheck } from '~/composables/useUpdateCheck'
import { toast } from '~/composables/useToast'

/**
 * Question posée aux super-administrateurs tant que personne n'a choisi : être prévenu des nouvelles versions de Looty ?
 * Fermer sans répondre la repose à la prochaine ouverture ; « Non merci » est définitif (modifiable dans Administration).
 */
const { t } = useI18n()
const { data, choose } = useUpdateCheck()
const open = ref(true)
const busy = ref<'yes' | 'no' | null>(null)
async function answer(yes: boolean) {
  busy.value = yes ? 'yes' : 'no'
  try {
    await choose(yes)
    open.value = false
    toast.success(t(yes ? 'updateCheck.on' : 'updateCheck.off'))
  } catch { /* toast par api() */ } finally { busy.value = null }
}
</script>

<template>
  <UiDialog v-model:open="open" :title="t('updateCheck.askTitle')" :description="t('updateCheck.askHint')" :width="500">
    <ul class="uc-list">
      <li><Check :size="15" aria-hidden="true" /> {{ t(data?.email_available ? 'updateCheck.pointNotifyEmail' : 'updateCheck.pointNotify') }}</li>
      <li><Check :size="15" aria-hidden="true" /> {{ t('updateCheck.pointManual') }}</li>
      <li><Check :size="15" aria-hidden="true" /> {{ t('updateCheck.pointPrivacy') }}</li>
    </ul>
    <template #footer>
      <UiButton variant="ghost" :loading="busy === 'no'" :disabled="!!busy" @click="answer(false)">{{ t('updateCheck.no') }}</UiButton>
      <UiButton variant="primary" :icon="BellRing" :loading="busy === 'yes'" :disabled="!!busy" @click="answer(true)">{{ t('updateCheck.yes') }}</UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.uc-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 10px; color: var(--text-2); font-size: var(--fs-md); line-height: 1.5; }
.uc-list li { display: flex; gap: 10px; }
.uc-list svg { flex: none; margin-top: 2px; color: var(--accent-text); }
</style>
