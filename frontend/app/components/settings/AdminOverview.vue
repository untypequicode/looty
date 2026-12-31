<script setup lang="ts">
import { Users, Building2, Kanban, CircleDot, FileText, Paperclip, Activity, UserPlus } from 'lucide-vue-next'
import { useQuery } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'

interface Stats {
  total_users: number; active_users_7d: number; new_users_30d: number; suspended_users: number
  total_workspaces: number; total_boards: number; total_tasks: number; open_tasks: number
  total_pages: number; total_attachments: number; total_attachments_size: number
}
const { t } = useI18n()
const { data } = useQuery({ queryKey: ['admin', 'stats'], queryFn: () => api<{ stats: Stats; activity: { day: string; tasks: number; pages: number }[] }>('/api/admin/stats') })

function bytes(n: number) {
  if (!n) return '0 B'
  const u = ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.min(u.length - 1, Math.floor(Math.log(n) / Math.log(1024)))
  return `${(n / 1024 ** i).toFixed(i ? 1 : 0)} ${u[i]}`
}
const tiles = computed(() => {
  const s = data.value?.stats
  if (!s) return []
  return [
    { key: 'users', icon: Users, value: s.total_users, label: t('settings.admin.users'), sub: t('settings.admin.suspended', { count: s.suspended_users }) },
    { key: 'active', icon: Activity, value: s.active_users_7d, label: t('settings.admin.active7d'), sub: t('settings.admin.ofUsers', { count: s.total_users }) },
    { key: 'new', icon: UserPlus, value: s.new_users_30d, label: t('settings.admin.new30d') },
    { key: 'ws', icon: Building2, value: s.total_workspaces, label: t('settings.admin.workspaces') },
    { key: 'boards', icon: Kanban, value: s.total_boards, label: t('settings.admin.boards') },
    { key: 'tasks', icon: CircleDot, value: s.total_tasks, label: t('settings.admin.tasks'), sub: t('settings.admin.open', { count: s.open_tasks }) },
    { key: 'pages', icon: FileText, value: s.total_pages, label: t('settings.admin.pages') },
    { key: 'files', icon: Paperclip, value: s.total_attachments, label: t('settings.admin.attachments'), sub: bytes(s.total_attachments_size) },
  ]
})
</script>

<template>
  <SettingsFinishSetup class="ss ov-finish" />
  <SettingsSection :description="t('settings.admin.overviewHint')">
    <template v-if="tiles.length">
      <SettingsStat v-for="tl in tiles" :key="tl.key" :icon="tl.icon" :label="tl.label" :value="tl.value.toLocaleString()" :sub="tl.sub" />
    </template>
    <div v-else class="ov-loading"><div v-for="n in 4" :key="n" class="skeleton" /></div>
  </SettingsSection>
  <SettingsSection :title="t('settings.admin.activity')" :description="t('settings.admin.activityHint')">
    <SettingsActivityChart v-if="data" :data="data.activity" />
    <div v-else class="skeleton ov-chart" />
  </SettingsSection>
</template>

<style scoped>
.ov-finish { margin-bottom: 20px; }
.ov-loading { display: grid; gap: 10px; padding: 14px 16px; }
.ov-loading .skeleton { height: 22px; border-radius: var(--r-sm); }
.ov-chart { height: 220px; margin: 16px; border-radius: var(--r-md); }
</style>
