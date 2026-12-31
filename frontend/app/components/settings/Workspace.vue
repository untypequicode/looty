<script setup lang="ts">
import { LogOut, Trash2 } from 'lucide-vue-next'
import { useQueryClient } from '@tanstack/vue-query'
import { useWorkspace, wsKeys } from '~/composables/useWorkspace'
import { api } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'
import { confirmDialog } from '~/composables/useConfirm'
import { toast } from '~/composables/useToast'
import { useTrash } from '~/composables/useTrash'
import { usePublicSettings } from '~/composables/useAppearance'
import { resolveAppearance } from '~/utils/appearance'

const { wsId, workspace, role, isAdmin } = useWorkspace()
const personal = computed(() => !!workspace.data.value?.personal)
// Apparence de l'espace (administrateurs) : null = défaut de l'instance.
const { data: publicSettings } = usePublicSettings()
const instanceLook = computed(() => resolveAppearance(null, null, null, publicSettings.value?.appearance))
async function saveLook(patch: { theme?: string | null; accent?: string | null }) {
  const cur = workspace.data.value
  const body = { theme: cur?.theme ?? null, accent: cur?.accent ?? null, ...patch }
  await api(`/api/workspaces/${wsId.value}/appearance`, { method: 'PUT', body })
  qcLook.setQueryData(wsKeys.one(wsId.value), (w: any) => (w ? { ...w, ...body } : w))
  qcLook.invalidateQueries({ queryKey: wsKeys.list })
  toast.success(t('common.saved'))
}
const qcLook = useQueryClient()
const { t } = useI18n()
const qc = useQueryClient()
const name = ref('')
watch(() => workspace.data.value?.name, (v) => { if (v) name.value = v }, { immediate: true })
const saving = ref(false)

// Corbeille : durée de conservation (administrateurs)
const RETENTION = [0, 7, 14, 30, 60, 90, 180, 365]
const trash = useTrash(wsId)
const retention = ref<number | null>(null)
const retentionItems = computed(() => RETENTION.map((d) => ({ value: String(d), label: d ? t('trash.days', { count: d }) : t('trash.off') })))
watch(() => trash.data.value?.retention_days, (d) => { if (d != null) retention.value = d }, { immediate: true })
async function saveRetention(days: number) {
  retention.value = days
  await api(`/api/workspaces/${wsId.value}/trash/settings`, { method: 'PUT', body: { retention_days: days } })
  trash.refetch()
  toast.success(t('common.saved'))
}

async function save() {
  saving.value = true
  try {
    await api(`/api/workspaces/${wsId.value}`, { method: 'PUT', body: { name: name.value.trim() } })
    qc.invalidateQueries({ queryKey: wsKeys.one(wsId.value) })
    qc.invalidateQueries({ queryKey: wsKeys.list })
    toast.success(t('common.saved'))
  } finally { saving.value = false }
}
async function leave() {
  if (!(await confirmDialog({ title: t('settings.ws.leaveTitle', { name: workspace.data.value?.name ?? '' }), message: t('settings.ws.leaveMessage'), danger: true, confirmLabel: t('settings.ws.leave') }))) return
  await api(`/api/workspaces/${wsId.value}/leave`, { method: 'POST' })
  await qc.invalidateQueries({ queryKey: wsKeys.list })
  localStorage.removeItem('looty.lastWorkspace')
  navigateTo('/')
}
async function remove() {
  const n = workspace.data.value?.name ?? ''
  if (!(await confirmDialog({ title: t('settings.ws.deleteTitle', { name: n }), message: t('settings.ws.deleteMessage'), danger: true, confirmLabel: t('common.delete'), typeToConfirm: n }))) return
  await api(`/api/workspaces/${wsId.value}`, { method: 'DELETE' })
  await qc.invalidateQueries({ queryKey: wsKeys.list })
  localStorage.removeItem('looty.lastWorkspace')
  navigateTo('/')
}
</script>

<template>
  <!-- Espace perso : ni nom ni rôle à régler, il est à soi. -->
  <SettingsSection :title="personal ? t('personal.title') : t('settings.ws.title')" :description="personal ? t('personal.hint') : t('settings.ws.description')">
    <SettingsRow v-if="!personal" anchor="space-name" :label="t('workspace.name')">
      <UiInput v-model="name" :disabled="!isAdmin" style="width: 260px" maxlength="120" />
      <UiButton v-if="isAdmin" variant="primary" size="sm" :disabled="!name.trim() || name.trim() === workspace.data.value?.name" :loading="saving" @click="save">{{ t('common.save') }}</UiButton>
    </SettingsRow>
    <SettingsRow v-if="!personal" :label="t('settings.ws.yourRole')"><span class="muted">{{ role ? t(`roles.${role}`) : '' }}</span></SettingsRow>
    <SettingsRow v-if="isAdmin && retention != null" anchor="trash" :label="t('trash.retention')" :hint="t('trash.retentionHint')">
      <UiCombobox :model-value="String(retention)" :items="retentionItems" :width="240" @update:model-value="(v) => saveRetention(Number(v))">
        <button class="ws-select set-select">{{ retentionItems.find((i) => i.value === String(retention))?.label }}</button>
      </UiCombobox>
    </SettingsRow>
  </SettingsSection>
  <SettingsSection anchor="space-theme" :title="t('appearance.wsSection')" :description="t('appearance.wsHint')">
    <SettingsAppearancePicker
      :theme="workspace.data.value?.theme ?? null" :accent="workspace.data.value?.accent ?? null"
      :inherited-theme="instanceLook.theme" :inherited-accent="instanceLook.accent" :inherit-label="t('appearance.fromInstance')" :disabled="!isAdmin"
      @update:theme="(v) => saveLook({ theme: v })" @update:accent="(v) => saveLook({ accent: v })"
    />
  </SettingsSection>
  <SettingsSection v-if="!personal" :title="t('settings.ws.danger')" danger>
    <SettingsRow anchor="leave" :label="t('settings.ws.leave')" :hint="t('settings.ws.leaveHint')">
      <UiButton size="sm" :icon="LogOut" @click="leave">{{ t('settings.ws.leave') }}</UiButton>
    </SettingsRow>
    <SettingsRow v-if="role === 'owner'" anchor="delete-space" :label="t('settings.ws.delete')" :hint="t('settings.ws.deleteHint')">
      <UiButton size="sm" variant="danger" :icon="Trash2" @click="remove">{{ t('common.delete') }}</UiButton>
    </SettingsRow>
  </SettingsSection>
</template>

<style scoped>
.ws-select { min-width: 200px; }
</style>
