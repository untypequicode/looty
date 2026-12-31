<script setup lang="ts">
import { useQueryClient } from '@tanstack/vue-query'
import { useWorkspace } from '~/composables/useWorkspace'
import { api } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'
import { toast } from '~/composables/useToast'
import { useMoodle, moodleKeys } from '~/composables/useMoodle'

/** Moodle et Drive : réglages communs à tout l'espace (administrateurs). */
const { wsId, isAdmin } = useWorkspace()
const { t } = useI18n()
const qc = useQueryClient()

const moodle = useMoodle(wsId)
const moodleUrl = ref('')
watch(() => moodle.data.value, (d) => { if (d) moodleUrl.value = d.url ?? '' }, { immediate: true })
const savingMoodle = ref(false)
async function saveMoodle() {
  savingMoodle.value = true
  try {
    await api(`/api/workspaces/${wsId.value}/moodle/settings`, { method: 'PUT', body: { url: moodleUrl.value.trim() || null } })
    qc.invalidateQueries({ queryKey: moodleKeys.overview(wsId.value) })
    toast.success(t('common.saved'))
  } finally { savingMoodle.value = false }
}

// Drive temporaire : durée maximale de conservation et quota
const DRIVE_DAYS = [1, 3, 7, 14, 30, 60, 90, 180, 365]
const driveDays = ref<string>('7')
const driveQuota = ref('2048')
const driveDaysItems = computed(() => DRIVE_DAYS.map((d) => ({ value: String(d), label: t('drive.days', { count: d }) })))
const driveDaysOpen = ref(false)
watch(isAdmin, async (admin) => {
  if (!admin) return
  const d = await api<{ max_days: number; quota_bytes: number }>(`/api/workspaces/${wsId.value}/drive`, { silent: true }).catch(() => null)
  if (d) { driveDays.value = String(d.max_days); driveQuota.value = String(Math.round(d.quota_bytes / 1048576)) }
}, { immediate: true })
async function saveDrive(days = driveDays.value) {
  driveDays.value = days
  await api(`/api/workspaces/${wsId.value}/drive/settings`, { method: 'PUT', body: { max_days: Number(days), quota_mb: Number(driveQuota.value) } })
  toast.success(t('common.saved'))
}
</script>

<template>
  <p class="tools-intro">{{ t('settings.toolsIntro') }}</p>
  <template v-if="isAdmin">
    <SettingsSection :title="t('nav.moodle')">
      <SettingsRow anchor="moodle" :label="t('moodle.settingLabel')" :hint="t('moodle.settingHint')">
        <div class="tools-row">
          <UiInput v-model="moodleUrl" :placeholder="moodle.data.value?.default_url ?? 'https://moodle.u-bordeaux.fr'" style="width: 260px" @keydown.enter="saveMoodle" />
          <UiButton v-if="!moodleUrl && moodle.data.value" size="sm" variant="ghost" @click="moodleUrl = moodle.data.value.default_url">{{ t('moodle.useDefault') }}</UiButton>
          <UiButton size="sm" :loading="savingMoodle" :disabled="(moodle.data.value?.url ?? '') === moodleUrl.trim()" @click="saveMoodle">{{ t('common.save') }}</UiButton>
        </div>
      </SettingsRow>
    </SettingsSection>
    <SettingsSection anchor="drive" :title="t('drive.title')" :description="t('drive.settingsHint')">
      <SettingsRow :label="t('drive.maxDuration')" :hint="t('drive.maxDurationHint')">
        <UiCombobox v-model:open="driveDaysOpen" :model-value="driveDays" :items="driveDaysItems" :width="200" @update:model-value="(v) => saveDrive(String(v))">
          <button class="tools-select set-select">{{ driveDaysItems.find((i) => i.value === driveDays)?.label }}</button>
        </UiCombobox>
      </SettingsRow>
      <SettingsRow :label="t('drive.quotaLabel')" :hint="t('drive.quotaHint')">
        <div class="tools-row"><UiInput v-model="driveQuota" type="number" min="50" style="width: 110px" @keydown.enter="saveDrive()" /><span class="muted">Mo</span><UiButton size="sm" @click="saveDrive()">{{ t('common.save') }}</UiButton></div>
      </SettingsRow>
    </SettingsSection>
  </template>
</template>

<style scoped>
.tools-intro { max-width: 68ch; margin: 0 0 20px; color: var(--text-2); font-size: var(--fs-md); line-height: 1.5; }
.tools-row { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; justify-content: flex-end; }
.tools-select { min-width: 200px; }
</style>
