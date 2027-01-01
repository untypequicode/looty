<script setup lang="ts">
import { Inbox, CheckCheck, AtSign, UserPlus, MessageSquare, MessageSquareText, Circle, Bell, BellRing, CalendarClock, CircleCheck, Mail, MailQuestion, CalendarHeart, GraduationCap, Megaphone, Share2, LockKeyhole, Check, X, PackageCheck, Hourglass } from 'lucide-vue-next'
import type { Notification } from '~/types'
import { useNotifications } from '~/composables/useNotifications'
import { usePendingMails } from '~/composables/useMailIntake'
import { useWorkspace, links } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'
// Application de bureau : notifications système de l'application, sans permission du navigateur.
import { isDesktop } from '~/composables/useDesktop'
import { motion } from '~/composables/useMotion'
import { api, errorMessage } from '~/composables/api'
import { toast } from '~/composables/useToast'

definePageMeta({ layout: 'workspace' })

const { notifications, isLoading, unread, markRead, markAllRead } = useNotifications()
const { wsId, member, pages, boards } = useWorkspace()
const { t, relativeTime } = useI18n()
const filter = ref<'all' | 'unread'>('all')

/** Demande d'accès à une page : on l'accepte ou la refuse depuis la notification. */
async function decide(n: Notification, decision: 'approve' | 'deny') {
  const page = n.target.split(':')[1]
  try {
    await api(`/api/workspaces/${wsId.value}/pages/${page}/access-requests/${n.data?.request_id}`, { method: 'POST', body: { decision, level: 'read' } })
    await markRead(n, true)
    toast.success(t(decision === 'approve' ? 'sharing.approved' : 'sharing.declined'))
  } catch (e) {
    toast.error(errorMessage(e))
  }
}
const { data: pending } = usePendingMails()
// Les mails à confirmer sont déjà en haut de la page : leur notification ferait doublon.
const list = computed(() => (notifications.value ?? []).filter((n) => (filter.value === 'all' || !n.read_at) && !(n.kind === 'mail_confirm' && pending.value?.length)))
const icons: Record<string, any> = { mention: AtSign, assigned: UserPlus, comment: MessageSquare, due_soon: CalendarClock, completed: CircleCheck, unblocked: Hourglass, mail: Mail, moodle: GraduationCap, event_tag: CalendarHeart, announcement: Megaphone, share: Share2, access_request: LockKeyhole, access_denied: LockKeyhole, portal_message: MessageSquareText, app_update: PackageCheck, mail_confirm: MailQuestion }

function targetLink(n: Notification): string {
  const [kind, id = ''] = n.target.split(':')
  if (kind === 'task' && n.data?.board_id) return links.task(wsId.value, n.data.board_id, id)
  if (kind === 'task') return links.taskById(wsId.value, id)
  if (n.kind === 'portal_message') return `${links.doc(wsId.value, id)}?tab=messages`
  if (kind === 'page') return links.doc(wsId.value, id) + (n.data?.comment_id ? `?comment=${n.data.comment_id}` : '')
  if (kind === 'event') return `${links.calendar(wsId.value)}?event=${id}`
  if (kind === 'board') return links.board(wsId.value, id)
  if (kind === 'mail') return links.mail(wsId.value, id)
  if (kind === 'moodle') return links.moodle(wsId.value)
  if (kind === 'announcement') return links.announcements(wsId.value)
  if (kind === 'intake') return links.inbox(wsId.value)
  if (kind === 'update') return links.settings(wsId.value, 'admin-status')
  return links.home(wsId.value)
}
function targetLabel(n: Notification): string {
  const [kind, id = ''] = n.target.split(':')
  if (kind === 'moodle' && n.data?.from) return `${n.data.from} — ${n.data.title ?? ''}`
  if (n.data?.title) return n.data.title
  if (kind === 'intake') return t('mailIntake.toConfirm', { count: n.data?.count ?? 1 })
  if (kind === 'mail' && n.data?.count) return t('mail.newCount', { count: n.data.count })
  if (kind === 'page') return pages.data.value?.find((p) => p.id === id)?.title || t('docs.untitled')
  if (kind === 'board') return boards.data.value?.find((b) => b.id === id)?.name || ''
  return ''
}

function open(n: Notification) {
  if (!n.read_at) markRead(n)
  navigateTo(targetLink(n))
}

// Notifications navigateur
const permission = ref(typeof window !== 'undefined' && 'Notification' in window ? window.Notification.permission : 'denied')
async function enableDesktop() {
  permission.value = await window.Notification.requestPermission()
}

const root = ref<HTMLElement | null>(null)
watch([list, root], () => nextTick(() => root.value && motion.stagger(root.value.querySelectorAll('.n-row'), { y: 4, each: 0.015 })), { once: true })

useListNav(root, {
  actions: {
    x: (id) => { const n = list.value.find((x) => x.id === id); if (n) markRead(n, !n.read_at) },
    'shift+x': () => { if (unread.value) markAllRead() },
  },
})

useHead({ title: () => t('nav.inbox') })
</script>

<template>
  <div class="page">
    <AppPageHeader heading :crumbs="[{ label: t('nav.inbox'), icon: Inbox }]">
      <UiSegmented v-model="filter" :options="[{ value: 'all', label: t('inbox.all') }, { value: 'unread', label: `${t('inbox.unread')}${unread ? ` · ${unread}` : ''}` }]" />
      <UiTooltip :text="t('inbox.markAllRead')">
        <UiButton variant="ghost" size="sm" :icon="CheckCheck" :disabled="!unread" @click="markAllRead" />
      </UiTooltip>
    </AppPageHeader>
  
    <div ref="root" class="page-body page-read">
      <div v-if="permission === 'default' && !isDesktop" class="desktop-banner">
        <BellRing :size="16" />
        <span>{{ t('inbox.enableDesktop') }}</span>
        <UiButton size="xs" variant="primary" @click="enableDesktop">{{ t('common.enable') }}</UiButton>
      </div>
  
      <InboxMailConfirm />

      <div v-if="isLoading" class="list spanel"><div v-for="i in 6" :key="i" class="skeleton" style="height: 52px; margin: 6px 12px" /></div>
      <UiEmpty v-else-if="!list.length && !pending?.length" :icon="Bell" :title="filter === 'unread' ? t('inbox.allCaughtUp') : t('inbox.empty')" :description="t('inbox.emptyHint')" />
      <div v-else-if="list.length" class="list spanel">
        <div v-for="n in list" :key="n.id" class="n-wrap">
        <button class="n-row" :data-nav-id="n.id" :class="{ unread: !n.read_at }" @click="open(n)">
          <span class="n-avatar">
            <UiAvatar :name="n.actor_name" :src="member(n.actor_id)?.avatar_url" :size="28" />
            <span class="n-kind"><component :is="icons[n.kind] ?? Bell" :size="10" /></span>
          </span>
          <span class="n-body">
            <span class="n-title truncate">{{ targetLabel(n) }}</span>
            <span class="n-desc truncate">{{ t(`inbox.kinds.${n.kind}`, { name: n.actor_name || '?', title: '' }) }}</span>
          </span>
          <time class="n-time stime">{{ relativeTime(n.created_at) }}</time>
          <UiTooltip :text="n.read_at ? t('inbox.markUnread') : t('inbox.markRead')">
            <span class="n-dot" role="button" @click.stop="markRead(n, !n.read_at)"><Circle :size="8" :fill="n.read_at ? 'none' : 'currentColor'" /></span>
          </UiTooltip>
        </button>
        <div v-if="n.kind === 'access_request' && !n.read_at" class="n-actions">
          <UiButton size="xs" variant="primary" :icon="Check" @click="decide(n, 'approve')">{{ t('sharing.approve') }}</UiButton>
          <UiButton size="xs" :icon="X" @click="decide(n, 'deny')">{{ t('sharing.deny') }}</UiButton>
        </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.spanel { background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--r-md); box-shadow: var(--shadow-card); overflow: hidden; }
.n-wrap + .n-wrap { border-top: 1px solid var(--border); }
.desktop-banner {
  display: flex; align-items: center; gap: 10px; padding: 10px 16px; margin-bottom: 12px;
  border-radius: var(--r-md); background: var(--accent-soft); color: var(--accent-text); font-size: var(--fs-md);
}
.desktop-banner span { flex: 1; }
.n-row {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  padding: 10px 16px;
  text-align: left;
  transition: background var(--dur-fast);
}
.n-actions { display: flex; gap: 8px; padding: 0 16px 10px 56px; }
.n-row:hover { background: var(--bg-hover); }
.n-row:focus-visible { outline-offset: -2px; }
.n-avatar { position: relative; flex: none; }
.n-kind {
  position: absolute; right: -3px; bottom: -3px; width: 16px; height: 16px; border-radius: 50%;
  display: grid; place-items: center; background: var(--bg-elevated); color: var(--text-2);
  box-shadow: 0 0 0 2px var(--bg-card);
}
.n-body { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
.n-title { font-weight: 500; color: var(--text-2); }
.n-row.unread .n-title { color: var(--text); font-weight: 600; }
.n-desc { font-size: var(--fs-sm); color: var(--text-2); }
.stime { flex: none; font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text-2); white-space: nowrap; }
.n-dot { width: 20px; height: 20px; display: grid; place-items: center; color: var(--accent); border-radius: 50%; }
.n-row:not(.unread) .n-dot { color: var(--text-4); opacity: 0; }
.n-row:hover .n-dot, .n-dot:focus-visible { opacity: 1; }
</style>
