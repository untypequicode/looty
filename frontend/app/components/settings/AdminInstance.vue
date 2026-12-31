<script setup lang="ts">
import { Upload, Trash2 } from 'lucide-vue-next'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { api, uploadFile } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'
import { toast } from '~/composables/useToast'
import { confirmDialog } from '~/composables/useConfirm'

interface Settings { app_name: string; favicon_url?: string | null; allow_public_signups: boolean; umami_website_id?: string | null; umami_script_url?: string | null; default_locale?: 'fr' | 'en' | null; default_timezone?: string | null; calls_enabled: boolean; calls_max_participants: number; calls_video: boolean; calls_screen_share: boolean; tunnels_enabled: boolean; tunnels_max_per_user: number; tunnels_max_token_days: number; tunnels_max_streams: number; tunnels_max_kbps: number; tunnels_kinds: string[]; tunnels_audit_days: number; latex_install_enabled: boolean; portals_without_account: boolean; portals_custom_css: boolean; mcp_enabled: boolean }
// Assistant de premier lancement : les mises à jour y ont leur propre étape.
defineProps<{ setup?: boolean }>()
const { t } = useI18n()
const qc = useQueryClient()
const { data } = useQuery({ queryKey: ['admin', 'settings'], queryFn: () => api<Settings>('/api/admin/settings') })
const form = reactive<Settings>({ app_name: 'Looty', favicon_url: null, allow_public_signups: true, umami_website_id: '', umami_script_url: '', default_locale: null, default_timezone: null, calls_enabled: true, calls_max_participants: 6, calls_video: true, calls_screen_share: true, tunnels_enabled: false, tunnels_max_per_user: 20, tunnels_max_token_days: 365, tunnels_max_streams: 16, tunnels_max_kbps: 0, tunnels_kinds: ['jupyter', 'latex', 'http'], tunnels_audit_days: 90, latex_install_enabled: true, portals_without_account: true, portals_custom_css: false, mcp_enabled: true })
const num = (k: 'tunnels_max_per_user' | 'tunnels_max_token_days' | 'tunnels_max_streams' | 'tunnels_max_kbps' | 'tunnels_audit_days') => (v: string | number | null | undefined) => { form[k] = Number(v) }
const kinds = ['jupyter', 'latex', 'http']
function toggleKind(k: string, on: boolean) { form.tunnels_kinds = on ? [...new Set([...form.tunnels_kinds, k])] : form.tunnels_kinds.filter((x) => x !== k) }
const tunnelsValid = computed(() => form.tunnels_max_per_user >= 1 && form.tunnels_max_per_user <= 100 && form.tunnels_max_token_days >= 1 && form.tunnels_max_token_days <= 365 && form.tunnels_max_streams >= 1 && form.tunnels_max_streams <= 64 && (form.tunnels_max_kbps === 0 || (form.tunnels_max_kbps >= 16 && form.tunnels_max_kbps <= 1000000)) && form.tunnels_audit_days >= 1 && form.tunnels_audit_days <= 365)
watch(data, (d) => { if (d) Object.assign(form, { ...d, umami_website_id: d.umami_website_id ?? '', umami_script_url: d.umami_script_url ?? '' }) }, { immediate: true })
// Paquets LaTeX de l'instance (ADR 0025) : ajoutés depuis les projets, retirés ici.
interface LatexPackage { name: string; installed_at: string; installed_by_name: string | null; project_name: string | null }
const { data: latex } = useQuery({ queryKey: ['admin', 'latex-packages'], queryFn: () => api<{ available: boolean; packages: LatexPackage[] }>('/api/admin/latex-packages') })
const removing = ref<string | null>(null)
async function removePackage(p: LatexPackage) {
  if (!(await confirmDialog({ title: t('settings.instance.latexRemoveTitle', { name: p.name }), message: t('settings.instance.latexRemoveMessage'), confirmLabel: t('settings.instance.latexRemove'), danger: true }))) return
  removing.value = p.name
  try {
    await api(`/api/admin/latex-packages/${encodeURIComponent(p.name)}`, { method: 'DELETE' })
    qc.invalidateQueries({ queryKey: ['admin', 'latex-packages'] })
  } finally { removing.value = null }
}
const saving = ref(false)
const uploading = ref(false)
const fileInput = ref<HTMLInputElement | null>(null)

const tzOpen = ref(false)
const tzItems = computed(() => [{ value: '', label: t('settings.instance.noDefault') }, ...(((Intl as any).supportedValuesOf?.('timeZone') ?? []) as string[]).map((z) => ({ value: z, label: z.replace(/_/g, ' ') }))])
const localeItems = computed(() => [{ value: '', label: t('settings.instance.noDefault') }, { value: 'fr', label: 'Français' }, { value: 'en', label: 'English' }])
const localeOpen = ref(false)

async function onFile(e: Event) {
  const f = (e.target as HTMLInputElement).files?.[0]
  if (!f) return
  uploading.value = true
  try { form.favicon_url = (await uploadFile(f)).url } finally { uploading.value = false }
}
async function save() {
  saving.value = true
  try {
    await api('/api/admin/settings', { method: 'PUT', body: { ...form, umami_website_id: form.umami_website_id || null, umami_script_url: form.umami_script_url || null } })
    qc.invalidateQueries({ queryKey: ['admin', 'settings'] })
    qc.invalidateQueries({ queryKey: ['public-settings'] })
    toast.success(t('common.saved'))
  } finally { saving.value = false }
}
</script>

<template>
  <SettingsUpdateCheck v-if="!setup" />
  <SettingsSection anchor="branding" :title="t('settings.instance.branding')">
    <SettingsRow :label="t('settings.instance.appName')" :hint="t('settings.instance.appNameHint')">
      <UiInput v-model="form.app_name" style="width: 240px" maxlength="60" />
    </SettingsRow>
    <SettingsRow :label="t('settings.instance.favicon')" :hint="t('settings.instance.faviconHint')">
      <img v-if="form.favicon_url" :src="form.favicon_url" class="fav" alt="" />
      <UiButton size="sm" :icon="Upload" :loading="uploading" @click="fileInput?.click()">{{ t('common.upload') }}</UiButton>
      <UiButton v-if="form.favicon_url" size="sm" variant="ghost" :icon="Trash2" :aria-label="t('common.remove')" @click="form.favicon_url = null" />
      <input ref="fileInput" type="file" accept="image/png,image/x-icon,image/svg+xml,image/webp" hidden @change="onFile" />
    </SettingsRow>
  </SettingsSection>
  <SettingsSection :title="t('settings.instance.access')">
    <SettingsRow anchor="signups" :label="t('settings.instance.signups')" :hint="t('settings.instance.signupsHint')">
      <UiSwitch v-model="form.allow_public_signups" />
    </SettingsRow>
  </SettingsSection>
  <SettingsSection anchor="calls" :title="t('settings.instance.calls')" :description="t('settings.instance.callsHint')">
    <SettingsRow :label="t('settings.instance.callsEnabled')" :hint="t('settings.instance.callsEnabledHint')">
      <UiSwitch v-model="form.calls_enabled" />
    </SettingsRow>
    <SettingsRow :label="t('settings.instance.callsMax')" :hint="t('settings.instance.callsMaxHint')">
      <UiInput :model-value="form.calls_max_participants" @update:model-value="(v: string | number | null | undefined) => (form.calls_max_participants = Number(v))" type="number" min="2" max="12" style="width: 90px" :disabled="!form.calls_enabled" />
    </SettingsRow>
    <SettingsRow :label="t('settings.instance.callsVideo')" :hint="t('settings.instance.callsVideoHint')">
      <UiSwitch v-model="form.calls_video" :disabled="!form.calls_enabled" />
    </SettingsRow>
    <SettingsRow :label="t('settings.instance.callsShare')">
      <UiSwitch v-model="form.calls_screen_share" :disabled="!form.calls_enabled" />
    </SettingsRow>
  </SettingsSection>
  <SettingsSection anchor="mcp-admin" :title="t('mcp.admin.title')">
    <SettingsRow :label="t('mcp.admin.enabled')" :hint="t('mcp.admin.enabledHint')">
      <UiSwitch v-model="form.mcp_enabled" data-testid="mcp-enabled" />
    </SettingsRow>
  </SettingsSection>
  <SettingsAdminGoogleDrive v-if="!setup" />
  <SettingsSection anchor="tunnels-admin" :title="t('settings.instance.tunnels')" :description="t('settings.instance.tunnelsHint')">
    <SettingsRow :label="t('settings.instance.tunnelsEnabled')" :hint="t('settings.instance.tunnelsEnabledHint')">
      <UiSwitch v-model="form.tunnels_enabled" />
    </SettingsRow>
    <SettingsRow :label="t('settings.instance.tunnelsMax')" :hint="t('settings.instance.tunnelsMaxHint')">
      <UiInput :model-value="form.tunnels_max_per_user" type="number" min="1" max="100" style="width: 90px" :disabled="!form.tunnels_enabled" @update:model-value="num('tunnels_max_per_user')" />
    </SettingsRow>
    <SettingsRow :label="t('settings.instance.tunnelsDays')" :hint="t('settings.instance.tunnelsDaysHint')">
      <UiInput :model-value="form.tunnels_max_token_days" type="number" min="1" max="365" style="width: 90px" :disabled="!form.tunnels_enabled" @update:model-value="num('tunnels_max_token_days')" />
    </SettingsRow>
    <SettingsRow :label="t('settings.instance.tunnelsStreams')" :hint="t('settings.instance.tunnelsStreamsHint')">
      <UiInput :model-value="form.tunnels_max_streams" type="number" min="1" max="64" style="width: 90px" :disabled="!form.tunnels_enabled" @update:model-value="num('tunnels_max_streams')" />
    </SettingsRow>
    <SettingsRow :label="t('settings.instance.tunnelsRate')" :hint="t('settings.instance.tunnelsRateHint')">
      <UiInput :model-value="form.tunnels_max_kbps" type="number" min="0" max="1000000" style="width: 110px" :disabled="!form.tunnels_enabled" @update:model-value="num('tunnels_max_kbps')" />
    </SettingsRow>
    <SettingsRow :label="t('settings.instance.tunnelsKinds')">
      <label v-for="k in kinds" :key="k" class="kind"><UiSwitch :model-value="form.tunnels_kinds.includes(k)" :disabled="!form.tunnels_enabled" @update:model-value="(v: boolean) => toggleKind(k, v)" /> {{ k }}</label>
    </SettingsRow>
    <SettingsRow :label="t('settings.instance.tunnelsAuditDays')" :hint="t('settings.instance.tunnelsAuditDaysHint')">
      <UiInput :model-value="form.tunnels_audit_days" type="number" min="1" max="365" style="width: 90px" @update:model-value="num('tunnels_audit_days')" />
    </SettingsRow>
  </SettingsSection>
  <SettingsSection anchor="portals-admin" :title="t('portal.links.title')">
    <SettingsRow :label="t('portal.admin.title')" :hint="t('portal.admin.hint')">
      <UiSwitch v-model="form.portals_without_account" data-testid="portals-without-account" />
    </SettingsRow>
    <SettingsRow :label="t('portal.admin.css')" :hint="t('portal.admin.cssHint')">
      <UiSwitch v-model="form.portals_custom_css" data-testid="portals-custom-css" />
    </SettingsRow>
  </SettingsSection>
  <SettingsSection anchor="latex-admin" :title="t('settings.instance.latex')" :description="t('settings.instance.latexHint')">
    <SettingsRow :label="t('settings.instance.latexInstall')" :hint="latex && !latex.available ? t('settings.instance.latexUnavailable') : t('settings.instance.latexInstallHint')">
      <UiSwitch v-model="form.latex_install_enabled" data-testid="latex-install-enabled" />
    </SettingsRow>
    <SettingsRow :label="t('settings.instance.latexPackages')" :hint="latex?.packages.length ? undefined : t('settings.instance.latexNone')">
      <ul v-if="latex?.packages.length" class="tex-list" data-testid="latex-packages">
        <li v-for="p in latex.packages" :key="p.name">
          <code>{{ p.name }}</code>
          <span class="tex-meta">{{ [p.project_name, p.installed_by_name, new Date(p.installed_at).toLocaleDateString()].filter(Boolean).join(' · ') }}</span>
          <UiButton size="xs" variant="ghost" :icon="Trash2" :aria-label="t('settings.instance.latexRemove')" :loading="removing === p.name" @click="removePackage(p)" />
        </li>
      </ul>
    </SettingsRow>
  </SettingsSection>
  <SettingsTunnelAudit />
  <SettingsSection anchor="defaults" :title="t('settings.instance.defaults')" :description="t('settings.instance.defaultsHint')">
    <SettingsRow :label="t('settings.instance.defaultLocale')">
      <UiCombobox v-model:open="localeOpen" :model-value="form.default_locale ?? ''" :items="localeItems" :width="200" placement="bottom-end" @update:model-value="(v) => (form.default_locale = v ? (String(v) as 'fr' | 'en') : null)">
        <button class="tz-select set-select">{{ localeItems.find((i) => i.value === (form.default_locale ?? ''))?.label }}</button>
      </UiCombobox>
    </SettingsRow>
    <SettingsRow :label="t('settings.instance.defaultTimezone')">
      <UiCombobox v-model:open="tzOpen" :model-value="form.default_timezone ?? ''" :items="tzItems" :width="280" placement="bottom-end" @update:model-value="(v) => (form.default_timezone = v ? String(v) : null)">
        <button class="tz-select set-select">{{ form.default_timezone ? form.default_timezone.replace(/_/g, ' ') : t('settings.instance.noDefault') }}</button>
      </UiCombobox>
    </SettingsRow>
  </SettingsSection>
  <SettingsSection anchor="umami" :title="t('settings.instance.analytics')" :description="t('settings.instance.analyticsHint')">
    <SettingsRow label="Website ID"><UiInput v-model="form.umami_website_id" placeholder="xxxxxxxx-xxxx-…" style="width: 280px" /></SettingsRow>
    <SettingsRow :label="t('settings.instance.scriptUrl')"><UiInput v-model="form.umami_script_url" placeholder="https://analytics.example.com/script.js" style="width: 280px" /></SettingsRow>
  </SettingsSection>
  <div class="actions"><UiButton variant="primary" :loading="saving" :disabled="!form.app_name.trim() || !(form.calls_max_participants >= 2 && form.calls_max_participants <= 12) || !tunnelsValid" @click="save">{{ t('common.save') }}</UiButton></div>
</template>

<style scoped>
.tz-select { min-width: 200px; }
.fav { width: 28px; height: 28px; border-radius: var(--r-sm); object-fit: contain; background: var(--bg-hover); }
.kind { display: inline-flex; align-items: center; gap: 6px; margin-left: 12px; }
.tex-list { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 2px; min-width: 0; max-width: 420px; }
.tex-list li { display: flex; align-items: center; gap: 8px; min-width: 0; }
.tex-list code { font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text); }
.tex-meta { flex: 1; min-width: 0; font-size: var(--fs-xs); color: var(--text-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.actions { display: flex; justify-content: flex-end; margin-top: 14px; }
</style>
