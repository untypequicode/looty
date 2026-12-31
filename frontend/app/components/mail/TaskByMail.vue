<script setup lang="ts">
import { Copy, Settings2 } from 'lucide-vue-next'
import { useMyIntake } from '~/composables/useMailIntake'
import { useWorkspace, links } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'
import { toast } from '~/composables/useToast'

/** Mode d'emploi de l'adresse de Looty, ouvert depuis la page Mail. */
const open = defineModel<boolean>('open', { default: false })
const { t } = useI18n()
const { wsId } = useWorkspace()
const { data } = useMyIntake()
const known = computed(() => data.value?.emails.filter((e) => e.verified).map((e) => e.email) ?? [])
function copy() {
  navigator.clipboard.writeText(data.value!.address)
  toast.success(t('common.copied'))
}
</script>

<template>
  <UiDialog v-model:open="open" :title="t('mailIntake.title')" :description="t('mailIntake.howTo')" :width="480">
    <div v-if="data?.enabled" class="tm">
      <div class="tm-address"><code>{{ data.address }}</code><UiButton size="sm" variant="primary" :icon="Copy" @click="copy">{{ t('common.copy') }}</UiButton></div>
      <MailAddressWarning />
      <dl class="tm-facts">
        <dt>{{ t('mailIntake.goesTo') }}</dt><dd>{{ data.default_board?.name ?? t('mailIntake.toSort') }}</dd>
        <template v-if="known.length"><dt>{{ t('mailIntake.writeFrom') }}</dt><dd>{{ known.join(', ') }}</dd></template>
      </dl>
      <p class="tm-tip">{{ t('mailIntake.boardTip') }}</p>
    </div>
    <template #footer>
      <UiButton variant="ghost" :icon="Settings2" @click="open = false; navigateTo(links.settings(wsId, 'mail-tasks'))">{{ t('mailIntake.manage') }}</UiButton>
      <UiButton @click="open = false">{{ t('common.close') }}</UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.tm { display: flex; flex-direction: column; gap: 14px; }
.tm-address { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 8px 8px 8px 12px; border: 1px solid var(--border); border-radius: var(--r-sm); background: var(--bg-panel); }
.tm-address code { min-width: 0; font-family: var(--font-mono); color: var(--text); overflow-wrap: anywhere; user-select: all; }
.tm-facts { display: grid; grid-template-columns: auto 1fr; gap: 6px 16px; margin: 0; font-size: var(--fs-md); }
.tm-facts dt { color: var(--text-2); }
.tm-facts dd { margin: 0; min-width: 0; color: var(--text); overflow-wrap: anywhere; }
.tm-tip { margin: 0; color: var(--text-2); font-size: var(--fs-sm); line-height: 1.5; }
</style>
