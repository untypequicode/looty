<script setup lang="ts">
import { Monitor, Sun, Moon, PanelLeftDashed } from 'lucide-vue-next'
import { useTheme, type ThemeMode } from '~/composables/useTheme'
import { useI18n, LOCALES, type Locale } from '~/composables/useI18n'
import { useUi } from '~/composables/useUi'
import { api } from '~/composables/api'
import { toast } from '~/composables/useToast'
import { shareLocation } from '~/composables/useRealtime'
import { tabsEnabled } from '~/composables/useTabs'
import { useUserPrefs } from '~/composables/usePrefs'
import { useAuth } from '~/composables/useAuth'
import { isAndroidBrowser, androidBannerHidden } from '~/composables/useAppHandoff'
import { useMemberPrefs as useWsPrefs } from '~/composables/usePrefs'
import { usePublicSettings } from '~/composables/useAppearance'
import { useWorkspace } from '~/composables/useWorkspace'
import { useSidebarLayout } from '~/composables/useSidebarLayout'
import { resolveAppearance } from '~/utils/appearance'

const { prefs, update: updatePrefs } = useUserPrefs()
const toolbarOpen = ref(false)
const spellOn = computed({ get: () => prefs.value.spellcheck !== false, set: (v: boolean) => updatePrefs({ spellcheck: v }) })
const spellLang = computed({ get: () => prefs.value.spellLang ?? '', set: (v: string) => updatePrefs({ spellLang: v || null }) })

const route = useRoute()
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
// Thème et couleur : pour tous ses espaces (users.look, users.accent), puis, au besoin, un choix propre à
// l'espace ouvert (workspace_members.prefs). null : comme le niveau au-dessus.
const { wsId, workspace: wsQuery } = useWorkspace()
const { data: publicSettings } = usePublicSettings()
const { prefs: wsPrefs, update: updateWsPrefs } = useWsPrefs<{ theme?: string; accent?: string }>(wsId)
const inherited = computed(() => resolveAppearance(null, null, wsQuery.data.value, publicSettings.value?.appearance))
const account = computed(() => ({ theme: user.value?.look, accent: user.value?.accent }))
const here = computed(() => resolveAppearance(null, account.value, wsQuery.data.value, publicSettings.value?.appearance))
async function onAccountLook(patch: { look?: string | null; accent?: string | null }) {
  await persist(patch)
  refresh()
}
const { customizeOpen } = useSidebarLayout(wsId)
/** Le choix propre à l'espace reste replié tant qu'il n'y en a pas. */
const hereOpen = ref(false)
const showHere = computed(() => hereOpen.value || !!wsPrefs.value?.theme || !!wsPrefs.value?.accent || route.hash === '#theme-here')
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
    <SettingsRow anchor="mode" :label="t('settings.theme')" :hint="t('settings.prefs.themeHint')">
      <UiSegmented :model-value="mode" size="md" :options="themes" @update:model-value="(v) => onTheme(v as ThemeMode)" />
    </SettingsRow>
    <SettingsRow anchor="theme" :label="t('appearance.accountTitle')" :hint="t('appearance.accountHint')" stacked>
      <SettingsAppearancePicker
        :theme="user?.look ?? null" :accent="user?.accent ?? null"
        :inherited-theme="inherited.theme" :inherited-accent="inherited.accent" :inherit-label="t('appearance.fromEachWorkspace')"
        @update:theme="(v) => onAccountLook({ look: v })" @update:accent="(v) => onAccountLook({ accent: v })"
      />
    </SettingsRow>
    <SettingsRow v-if="wsId" anchor="theme-here" :label="t('appearance.hereTitle')" :hint="t('appearance.memberHint')" :stacked="showHere">
      <UiButton v-if="!showHere" size="sm" @click="hereOpen = true">{{ t('appearance.hereChoose') }}</UiButton>
      <SettingsAppearancePicker
        v-else
        :theme="wsPrefs?.theme ?? null" :accent="wsPrefs?.accent ?? null"
        :inherited-theme="here.theme" :inherited-accent="here.accent" :inherit-label="user?.look || user?.accent ? t('appearance.fromAccount') : t('appearance.fromWorkspace')"
        @update:theme="(v) => onLook({ theme: v })" @update:accent="(v) => onLook({ accent: v })"
      />
    </SettingsRow>
    <SettingsRow anchor="language" :label="t('settings.prefs.language')" :hint="t('settings.prefs.languageHint')">
      <UiSegmented :model-value="locale" size="md" :options="LOCALES.map((l) => ({ value: l.code, label: l.label }))" @update:model-value="onLocale" />
    </SettingsRow>
    <SettingsRow anchor="timezone" :label="t('settings.prefs.timezone')" :hint="t('settings.prefs.timezoneHint')">
      <UiButton v-if="timezone !== deviceTz" size="sm" variant="ghost" @click="onTimezone(deviceTz)">{{ t('settings.prefs.timezoneDetect') }}</UiButton>
      <UiCombobox v-model:open="tzOpen" :model-value="timezone" :items="tzItems" :width="280" placement="bottom-end" @update:model-value="(v) => onTimezone(String(v))">
        <button class="tz-select set-select">{{ timezone.replace(/_/g, ' ') }}</button>
      </UiCombobox>
    </SettingsRow>
  </SettingsSection>
  <SettingsSection :title="t('settings.prefs.navigation')">
    <SettingsRow v-if="wsId" anchor="sidebar" :label="t('sidebarLayout.customize')" :hint="t('sidebarLayout.hint')">
      <UiButton size="sm" :icon="PanelLeftDashed" @click="customizeOpen = true">{{ t('settings.prefs.arrange') }}</UiButton>
    </SettingsRow>
    <SettingsRow anchor="sidebar-hidden" :label="t('settings.prefs.compactSidebar')" :hint="t('settings.prefs.compactSidebarHint')">
      <UiSwitch v-model="sidebarCollapsed" />
    </SettingsRow>
    <SettingsRow anchor="tabs" :label="t('tabs.show')" :hint="t('tabs.showHint')">
      <UiSwitch v-model="tabsEnabled" />
    </SettingsRow>
    <SettingsRow anchor="presence" :label="t('presence.share')" :hint="t('presence.shareHint')">
      <UiSwitch v-model="shareLocation" />
    </SettingsRow>
    <SettingsRow v-if="isAndroidBrowser" :label="t('handoff.showBanner')" :hint="t('handoff.showBannerHint')">
      <UiSwitch v-model="androidBanner" />
    </SettingsRow>
  </SettingsSection>
  <SettingsSection :title="t('toolbar.label')">
    <SettingsRow anchor="toolbar" :label="t('toolbar.customizeTitle')" :hint="t('toolbar.customizeHint')">
      <UiButton size="sm" data-open-toolbar-settings @click="toolbarOpen = true">{{ t('toolbar.customize') }}</UiButton>
    </SettingsRow>
  </SettingsSection>
  <DocToolbarSettings v-model:open="toolbarOpen" />
  <AppSidebarCustomize v-model:open="customizeOpen" />
  <SettingsSection anchor="spelling" :title="t('spell.title')">
    <SettingsRow :label="t('spell.check')" :hint="t('spell.checkHint')">
      <UiSwitch v-model="spellOn" />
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
