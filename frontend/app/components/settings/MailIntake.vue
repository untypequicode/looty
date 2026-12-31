<script setup lang="ts">
import { Copy, Mail, Plus, Trash2 } from 'lucide-vue-next'
import { useQueryClient } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { intakeKeys, useMyIntake, type IntakeEmail } from '~/composables/useMailIntake'
import { useWorkspace } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'
import { toast } from '~/composables/useToast'

/** Créer des tâches par mail : adresse à utiliser, tableau par défaut, adresses reconnues. */
const { t } = useI18n()
const qc = useQueryClient()
const { data } = useMyIntake()
const { boards } = useWorkspace()
const refresh = () => qc.invalidateQueries({ queryKey: intakeKeys.me })

function copy() {
  navigator.clipboard.writeText(data.value!.address)
  toast.success(t('common.copied'))
}
// Le tableau choisi peut être dans un autre espace que celui affiché : il reste dans la liste.
const boardItems = computed(() => {
  const d = data.value?.default_board
  const here = (boards.data.value ?? []).map((b) => ({ value: b.id, label: b.name }))
  return [{ value: '', label: t('mailIntake.toSort') }, ...(d && !here.some((b) => b.value === d.id) ? [{ value: d.id, label: d.name }] : []), ...here]
})
async function setBoard(id: string) {
  await api('/api/mail/intake/default-board', { method: 'PUT', body: { board_id: id || null } })
  refresh()
}

const email = ref('')
const busy = ref(false)
async function send(address: string) {
  busy.value = true
  try {
    await api('/api/mail/intake/emails', { method: 'POST', body: { email: address } })
    toast.success(t('mailIntake.linkSent', { email: address }))
    email.value = ''
    refresh()
  } catch { /* `api` a déjà affiché l'erreur */ } finally { busy.value = false }
}
async function remove(e: IntakeEmail) {
  await api(`/api/mail/intake/emails/${e.id}`, { method: 'DELETE' })
  refresh()
}
const hint = (e: IntakeEmail) => t(e.verified ? `mailIntake.source.${e.source}` : e.source === 'manual' ? 'mailIntake.waiting' : data.value?.can_verify ? 'mailIntake.unverified' : 'mailIntake.unverifiedStuck')
</script>

<template>
  <SettingsSection anchor="mail-tasks" v-if="data?.enabled" :title="t('mailIntake.title')" :description="t('mailIntake.description')" :icon="Mail">
    <SettingsRow :label="t('mailIntake.address')" :hint="t('mailIntake.addressHint')">
      <code class="mi-address">{{ data.address }}</code>
      <UiButton size="sm" variant="ghost" :icon="Copy" :aria-label="t('common.copy')" @click="copy" />
    </SettingsRow>
    <SettingsRow :label="t('mailIntake.defaultBoardLabel')" :hint="t('mailIntake.defaultBoardHint')">
      <UiCombobox :model-value="data.default_board?.id ?? ''" :items="boardItems" :width="260" placement="bottom-end" @update:model-value="setBoard($event as string)">
        <button type="button" class="set-select" :aria-label="t('mailIntake.defaultBoardLabel')">{{ data.default_board?.name ?? t('mailIntake.toSort') }}</button>
      </UiCombobox>
    </SettingsRow>
    <SettingsRow v-for="e in data.emails" :key="e.source + e.email" :label="e.email" :hint="hint(e)">
      <UiButton v-if="!e.verified && data.can_verify" size="sm" variant="ghost" :disabled="busy" @click="send(e.email)">{{ t('mailIntake.sendLink') }}</UiButton>
      <UiButton v-if="e.source === 'manual'" size="sm" variant="ghost" :icon="Trash2" :aria-label="`${t('common.remove')} ${e.email}`" @click="remove(e)" />
    </SettingsRow>
    <SettingsRow :label="t('mailIntake.add')" :hint="t(data.can_verify ? 'mailIntake.addHint' : 'mailIntake.addUnavailable')">
      <form v-if="data.can_verify" class="mi-add" @submit.prevent="send(email.trim())">
        <UiInput v-model="email" type="email" required maxlength="255" autocomplete="email" :aria-label="t('mailIntake.add')" />
        <UiButton type="submit" size="sm" :icon="Plus" :loading="busy" :disabled="!email.trim()">{{ t('common.add') }}</UiButton>
      </form>
    </SettingsRow>
  </SettingsSection>
</template>

<style scoped>
.mi-address { font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text); overflow-wrap: anywhere; user-select: all; }
.mi-add { display: flex; align-items: center; gap: 8px; }
.mi-add .input { width: 230px; }
</style>
