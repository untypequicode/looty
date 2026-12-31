<script setup lang="ts">
import { useAuth } from '~/composables/useAuth'
import { useI18n } from '~/composables/useI18n'
import { api } from '~/composables/api'
import { toast } from '~/composables/useToast'
import { reminderLabel, REMINDER_PRESETS } from '~/utils/reminders'

/** Rappel par défaut des tâches assignées (-1 : aucun). */
const { t } = useI18n()
const { user, refresh } = useAuth()
const open = ref(false)
const items = computed(() => [{ value: -1, label: t('taskReminder.none') }, ...REMINDER_PRESETS.map((m) => ({ value: m, label: reminderLabel(m, t) }))])
async function save(v: number) {
  await api('/api/user/preferences', { method: 'PUT', body: { default_reminder_minutes: v < 0 ? null : v } })
  toast.success(t('common.saved'))
  refresh()
}
</script>

<template>
  <SettingsSection :title="t('settings.prefs.reminders')">
    <SettingsRow anchor="reminder" :label="t('settings.prefs.defaultReminder')" :hint="t('settings.prefs.defaultReminderHint')">
      <UiCombobox v-model:open="open" :model-value="user?.default_reminder_minutes ?? -1" :items="items" :width="220" placement="bottom-end" @update:model-value="(v) => save(Number(v))">
        <button class="set-select reminder">{{ reminderLabel(user?.default_reminder_minutes ?? null, t) }}</button>
      </UiCombobox>
    </SettingsRow>
  </SettingsSection>
</template>

<style scoped>
.reminder { min-width: 200px; }
</style>
