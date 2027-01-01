<script setup lang="ts">
import { Monitor, Sun, Moon } from 'lucide-vue-next'
import { useTheme, type ThemeMode } from '~/composables/useTheme'
import { useI18n, LOCALES, type Locale } from '~/composables/useI18n'
import { useUi } from '~/composables/useUi'
import { api } from '~/composables/api'
import { toast } from '~/composables/useToast'
import { shareLocation } from '~/composables/useRealtime'
import { tabsEnabled } from '~/composables/useTabs'
import { useUserPrefs } from '~/composables/usePrefs'
import { useAuth } from '~/composables/useAuth'
import { reminderLabel, REMINDER_PRESETS } from '~/utils/reminders'
import { isAndroidBrowser, androidBannerHidden } from '~/composables/useAppHandoff'
import { useMemberPrefs as useWsPrefs } from '~/composables/usePrefs'
import { usePublicSettings } from '~/composables/useAppearance'
import { useWorkspace } from '~/composables/useWorkspace'
import { resolveAppearance } from '~/utils/appearance'

const { prefs, update: updatePrefs } = useUserPrefs()
const toolbarOpen = ref(false)
const spellOn = computed({ get: () => prefs.value.spellcheck !== false, set: (v: boolean) => updatePrefs({ spellcheck: v }) })
const spellLang = computed({ get: () => prefs.value.spellLang ?? '', set: (v: string) => updatePrefs({ spellLang: v || null }) })

const vimOn = computed({ get: () => !!prefs.value.vim, set: (v: boolean) => updatePrefs({ vim: v || null }) })

const { mode, setTheme } = useTheme()
const { locale, setLocale, t } = useI18n()
const { sidebarCollapsed } = useUi()
// Bannière « Ouvrir dans l'app Looty » : choix de cet appareil (navigateur Android seulement).
const androidBanner = computed({ get: () => !androidBannerHidden.value, set: (v: boolean) => { androidBannerHidden.value = !v } })

async function persist(body: Record<string, string | number | null>) {
  await api('/api/user/preferences', { method: 'PUT', body })
  toast.success(t('common.saved'))
}
function onTheme(m: ThemeMode) { setTheme(m); persist({ theme: m }) }
function onLocale(l: Locale) { setLocale(l); persist({ locale: l }) }

// Fuseau horaire du compte : celui de l'appareil est posé automatiquement au premier passage.
const { user, refresh } = useAuth()
const deviceTz = Intl.DateTimeFormat().resolvedOptions().timeZone
const timezone = computed(() => user.value?.timezone ?? deviceTz)
const tzOpen = ref(false)
const tzItems = computed(() => {
  const all: string[] = (Intl as any).supportedValuesOf?.('timeZone') ?? [deviceTz]
  return (all.includes(timezone.value) ? all : [timezone.value, ...all]).map((z) => ({ value: z, label: z.replace(/_/g, ' ') }))
})
async function onTimezone(z: string) {
  await persist({ timezone: z })
  refresh()
}
// Rappel par défaut des tâches assignées (-1 : aucun).
const remOpen = ref(false)
const remItems = computed(() => [{ value: -1, label: t('taskReminder.none') }, ...REMINDER_PRESETS.map((m) => ({ value: m, label: reminderLabel(m, t) }))])
const remValue = computed(() => user.value?.default_reminder_minutes ?? -1)
async function onReminder(v: number) {
  await persist({ default_reminder_minutes: v < 0 ? null : v })
  refresh()
}
// Thème et couleur pour soi dans l'espace ouvert (workspace_members.prefs) ; null : comme l'espace.
const { wsId, workspace: wsQuery } = useWorkspace()
const { data: publicSettings } = usePublicSettings()
const { prefs: wsPrefs, update: updateWsPrefs } = useWsPrefs<{ theme?: string; accent?: string }>(wsId)
const inherited = computed(() => resolveAppearance(null, wsQuery.data.value, publicSettings.value?.appearance))
async function onLook(patch: { theme?: string | null; accent?: string | null }) {
  await updateWsPrefs(patch)
  toast.success(t('common.saved'))
}
const themes = computed(() => [
  { value: 'system' as ThemeMode, label: t('settings.themeSystem'), icon: Monitor },
  { value: 'light' as ThemeMode, label: t('settings.themeLight'), icon: Sun },
  { value: 'dark' as ThemeMode, label: t('settings.themeDark'), icon: Moon },
])
</script>

<template>
  <SettingsSection :title="t('settings.prefs.appearance')">
    <SettingsRow :label="t('settings.theme')" :hint="t('settings.prefs.themeHint')">
      <UiSegmented :model-value="mode" size="md" :options="themes" @update:model-value="(v) => onTheme(v as ThemeMode)" />
    </SettingsRow>
    <SettingsRow :label="t('appearance.themeTitle')" :hint="wsId ? t('appearance.memberHint') : t('appearance.noWorkspace')" stacked>
      <SettingsAppearancePicker
        v-if="wsId"
        :theme="wsPrefs?.theme ?? null" :accent="wsPrefs?.accent ?? null"
        :inherited-theme="inherited.theme" :inherited-accent="inherited.accent" :inherit-label="t('appearance.fromWorkspace')"
        @update:theme="(v) => onLook({ theme: v })" @update:accent="(v) => onLook({ accent: v })"
      />
    </SettingsRow>
    <SettingsRow :label="t('settings.prefs.language')" :hint="t('settings.prefs.languageHint')">
      <UiSegmented :model-value="locale" size="md" :options="LOCALES.map((l) => ({ value: l.code, label: l.label }))" @update:model-value="onLocale" />
    </SettingsRow>
    <SettingsRow :label="t('settings.prefs.timezone')" :hint="t('settings.prefs.timezoneHint')">
      <UiButton v-if="timezone !== deviceTz" size="sm" variant="ghost" @click="onTimezone(deviceTz)">{{ t('settings.prefs.timezoneDetect') }}</UiButton>
      <UiCombobox v-model:open="tzOpen" :model-value="timezone" :items="tzItems" :width="280" placement="bottom-end" @update:model-value="(v) => onTimezone(String(v))">
        <button class="tz-select set-select">{{ timezone.replace(/_/g, ' ') }}</button>
      </UiCombobox>
    </SettingsRow>
    <SettingsRow :label="t('settings.prefs.defaultReminder')" :hint="t('settings.prefs.defaultReminderHint')">
      <UiCombobox v-model:open="remOpen" :model-value="remValue" :items="remItems" :width="220" placement="bottom-end" @update:model-value="(v) => onReminder(Number(v))">
        <button class="tz-select set-select">{{ reminderLabel(user?.default_reminder_minutes ?? null, t) }}</button>
      </UiCombobox>
    </SettingsRow>
    <SettingsRow :label="t('settings.prefs.compactSidebar')" :hint="t('settings.prefs.compactSidebarHint')">
      <UiSwitch v-model="sidebarCollapsed" />
    </SettingsRow>
    <SettingsRow :label="t('tabs.show')" :hint="t('tabs.showHint')">
      <UiSwitch v-model="tabsEnabled" />
    </SettingsRow>
    <SettingsRow :label="t('presence.share')" :hint="t('presence.shareHint')">
      <UiSwitch v-model="shareLocation" />
    </SettingsRow>
    <SettingsRow v-if="isAndroidBrowser" :label="t('handoff.showBanner')" :hint="t('handoff.showBannerHint')">
      <UiSwitch v-model="androidBanner" />
    </SettingsRow>
  </SettingsSection>
  <SettingsSection :title="t('toolbar.label')">
    <SettingsRow :label="t('toolbar.customizeTitle')" :hint="t('toolbar.customizeHint')">
      <UiButton size="sm" data-open-toolbar-settings @click="toolbarOpen = true">{{ t('toolbar.customize') }}</UiButton>
    </SettingsRow>
  </SettingsSection>
  <DocToolbarSettings v-model:open="toolbarOpen" />
  <SettingsSection :title="t('spell.title')">
    <SettingsRow :label="t('spell.check')" :hint="t('spell.checkHint')">
      <UiSwitch v-model="spellOn" />
    </SettingsRow>
    <SettingsRow :label="t('vim.label')" :hint="t('vim.hint')">
      <UiSwitch v-model="vimOn" :aria-label="t('vim.label')" />
    </SettingsRow>
    <SettingsRow v-if="spellOn" :label="t('spell.lang')" :hint="t('spell.langHint')">
      <UiSegmented v-model="spellLang" size="md" :options="[{ value: '', label: t('spell.auto') }, { value: 'fr', label: 'Français' }, { value: 'en', label: 'English' }]" />
    </SettingsRow>
  </SettingsSection>
</template>

<style scoped>
.ok { color: var(--green); font-weight: 500; }
.tz-select { min-width: 200px; }
</style>
