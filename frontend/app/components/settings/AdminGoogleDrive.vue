<script setup lang="ts">
import { BookOpen, CircleCheck, CircleMinus, CircleX, Copy, HardDrive, RefreshCw, TriangleAlert } from 'lucide-vue-next'
import { useQuery } from '@tanstack/vue-query'
import { api, errorMessage } from '~/composables/api'
import { currentLocale, useI18n } from '~/composables/useI18n'
import { toast } from '~/composables/useToast'

/** Mise en place de Google Drive : ce qui est réglé, ce qui manque et l'adresse à déclarer chez Google (ADR 0033). */
const { t } = useI18n()
const { data, error, isFetching, refetch } = useQuery({ queryKey: ['admin', 'google-drive'], queryFn: () => api<{ code: string; detail: string; redirect_uri: string }>('/api/admin/google-drive', { silent: true }), refetchOnWindowFocus: false })

const LOOK: Record<string, { icon: typeof CircleCheck; tone: string }> = {
  google_drive_ok: { icon: CircleCheck, tone: 'ok' },
  google_drive_off: { icon: CircleMinus, tone: 'off' },
  google_drive_unreachable: { icon: TriangleAlert, tone: 'warn' },
}
const look = computed(() => LOOK[data.value?.code ?? ''] ?? { icon: CircleX, tone: 'bad' })
const VARIABLES = ['GOOGLE_DRIVE_CLIENT_ID', 'GOOGLE_DRIVE_CLIENT_SECRET']
const ENV = VARIABLES.map((v) => `${v}=`).join('\n')
// Docker ne transmet au conteneur que les variables citées dans le fichier compose.
const COMPOSE = VARIABLES.map((v) => `${v}: \${${v}:-}`).join('\n')
const accepted = computed(() => /^(https:\/\/[^/:]*[a-z][^/:]*\.[^/]+|http:\/\/localhost(:\d+)?)\//i.test(data.value?.redirect_uri ?? ''))
const guide = computed(() => `https://looty.untypequicode.fr${currentLocale() === 'fr' ? '/fr' : ''}/docs/host/services/#google-drive`)

async function copy(text: string) {
  await navigator.clipboard.writeText(text)
  toast.success(t('common.copied'))
}
</script>

<template>
  <SettingsSection anchor="google-drive" title="Google Drive" :icon="HardDrive" :description="t('extStorage.admin.hint')">
    <template #actions>
      <a class="gd-guide" :href="guide" target="_blank" rel="noopener"><BookOpen :size="14" aria-hidden="true" /> {{ t('extStorage.admin.guide') }}</a>
      <UiButton size="sm" :icon="RefreshCw" :loading="isFetching" @click="refetch()">{{ t('extStorage.admin.check') }}</UiButton>
    </template>
    <SettingsRow :label="t('extStorage.admin.status')">
      <template #text>
        <p v-if="error" class="gd-state bad" role="alert">{{ errorMessage(error) }}</p>
        <p v-else-if="data" class="gd-state" :class="look.tone" role="status" :data-code="data.code">
          <component :is="look.icon" :size="15" aria-hidden="true" />
          <span v-if="data.code === 'google_drive_ok'">{{ t('extStorage.admin.ok') }}</span>
          <span v-else>{{ t(data.code === 'google_drive_off' ? 'extStorage.admin.off' : `doctor.msg.${data.code}`) }} <code v-if="data.detail">{{ data.detail }}</code></span>
        </p>
      </template>
    </SettingsRow>
    <SettingsRow v-if="data" :label="t('extStorage.admin.redirect')" :hint="t(accepted ? 'extStorage.admin.redirectHint' : 'extStorage.admin.needsHttps')" stacked>
      <code class="gd-value">{{ data.redirect_uri }}</code>
      <UiButton size="sm" :icon="Copy" @click="copy(data.redirect_uri)">{{ t('common.copy') }}</UiButton>
    </SettingsRow>
    <SettingsRow v-if="data && data.code !== 'google_drive_ok'" :label="t('extStorage.admin.variables')" :hint="t('extStorage.admin.variablesHint')" stacked>
      <code class="gd-value">{{ ENV }}</code>
      <UiButton size="sm" :icon="Copy" @click="copy(ENV)">{{ t('common.copy') }}</UiButton>
    </SettingsRow>
    <SettingsRow v-if="data && ['google_drive_off', 'google_drive_half'].includes(data.code)" label="docker-compose.yml" :hint="t('extStorage.admin.compose')" stacked>
      <code class="gd-value">{{ COMPOSE }}</code>
      <UiButton size="sm" :icon="Copy" @click="copy(COMPOSE)">{{ t('common.copy') }}</UiButton>
    </SettingsRow>
  </SettingsSection>
</template>

<style scoped>
.gd-guide { display: inline-flex; align-items: center; gap: 5px; color: var(--accent-text); font-size: var(--fs-sm); font-weight: 500; }
.gd-guide:hover { text-decoration: underline; text-underline-offset: 2px; }
.gd-guide:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 2px; border-radius: var(--r-xs); }
.gd-state { display: flex; align-items: flex-start; gap: 7px; margin: 4px 0 0; color: var(--text-2); font-size: var(--fs-sm); line-height: 1.45; overflow-wrap: anywhere; }
.gd-state svg { flex: none; margin-top: 2px; }
.gd-state.ok svg { color: var(--green); }
.gd-state.warn svg { color: var(--orange); }
.gd-state.bad svg { color: var(--red); }
.gd-state code, .gd-value { font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text); }
.gd-value { flex: 1; min-width: 0; padding: 7px 10px; border-radius: var(--r-sm); background: var(--bg-code); white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
