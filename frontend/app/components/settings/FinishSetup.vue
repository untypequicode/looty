<script setup lang="ts">
import { BellRing, DatabaseBackup, KeyRound, Mail, PackageCheck, Stethoscope } from 'lucide-vue-next'
import { useQuery } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { useAuth } from '~/composables/useAuth'
import { useI18n } from '~/composables/useI18n'
import { useUserPrefs } from '~/composables/usePrefs'
import { useUpdateCheck } from '~/composables/useUpdateCheck'
import { links, useWorkspaceId } from '~/composables/useWorkspace'

/**
 * « Finir la configuration » : ce que l'assistant de premier lancement ne demande plus.
 * Sur l'accueil (`home`), seulement pour qui vient de terminer l'assistant.
 */
const props = defineProps<{ home?: boolean }>()
const { t } = useI18n()
const wsId = useWorkspaceId()
const { user } = useAuth()
const { prefs, update } = useUserPrefs()
const wanted = computed(() => !!user.value?.is_super_admin && prefs.value.finishSetup !== false && (!props.home || prefs.value.finishSetup === true))
const updates = useUpdateCheck()
const { data: status } = useQuery({ queryKey: ['admin', 'status'], queryFn: () => api<{ backup: { last_at: string | null; schedule: string } }>('/api/admin/status', { silent: true }), enabled: wanted })
const { data: state } = useQuery({ queryKey: ['setup', 'state'], queryFn: () => api<{ oidc_providers?: number }>('/api/setup/state', { silent: true }), enabled: wanted })
const go = (id: string) => () => { navigateTo(links.settings(wsId.value, id)) }
const steps = computed(() => [
  { id: 'email', label: t('adminSetup.email'), hint: t('adminSetup.emailHint'), icon: Mail, done: !!updates.data.value?.email_available, run: go('admin-email') },
  { id: 'push', label: t('adminSetup.push'), hint: t('adminSetup.pushHint'), icon: BellRing, done: location.protocol === 'https:', run: go('admin-doctor') },
  { id: 'updates', label: t('adminSetup.updates'), hint: t('adminSetup.updatesHint'), icon: PackageCheck, done: !!updates.data.value && !updates.data.value.ask, run: go('updates') },
  { id: 'auth', label: t('adminSetup.auth'), hint: t('adminSetup.authHint'), icon: KeyRound, done: !!state.value?.oidc_providers, run: go('admin-providers') },
  { id: 'backups', label: t('adminSetup.backups'), hint: t('adminSetup.backupsHint'), icon: DatabaseBackup, done: !!status.value && status.value.backup.schedule !== 'off', run: go('backup-schedule') },
])
const ready = computed(() => !!updates.data.value && !!status.value && !!state.value)
</script>

<template>
  <div v-if="wanted && ready && steps.some((s) => !s.done)" class="fs">
    <HomeStepsCard :title="t('adminSetup.title')" :hint="t('adminSetup.hint')" :hide-label="t('adminSetup.hide')" :steps="steps" @hide="update({ finishSetup: false })" />
    <NuxtLink :to="links.settings(wsId, 'admin-doctor')" class="fs-doctor"><Stethoscope :size="14" /> {{ t('adminSetup.doctor') }}</NuxtLink>
  </div>
</template>

<style scoped>
.fs-doctor { display: inline-flex; align-items: center; gap: 6px; margin: 8px 0 0 4px; color: var(--accent-text); font-size: var(--fs-md); }
.fs-doctor:hover { text-decoration: underline; text-underline-offset: 3px; }
.fs-doctor:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 2px; border-radius: var(--r-xs); }
</style>
