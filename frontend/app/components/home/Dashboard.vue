<script setup lang="ts">
import { useCalendars, useCalendarEvents, useCalendarPrefs, startOfDay, addDays, sameDay } from '~/composables/useCalendar'
import { Home, CircleUserRound, AlertTriangle, CheckCircle2, FileText, Kanban, ArrowRight, Plus, Activity, Sun, CalendarDays, MapPin, LayoutGrid, Star, Inbox as InboxIcon, NotebookPen, Users, Mail, BadgeCheck, CalendarHeart, CalendarRange, GraduationCap, BookOpenText, GripVertical, X, Megaphone, Pin, Lock, LockOpen } from 'lucide-vue-next'
import { useTodayClasses, useClassLinks } from '~/composables/useClasses'
import { useMemberPrefs } from '~/composables/usePrefs'
import { useDashboard } from '~/composables/useDashboard'
import { parseInsightWidget } from '~/utils/boardInsights'
import { useNotifications } from '~/composables/useNotifications'
import { useAnnouncements } from '~/composables/useAnnouncements'
import { useMailAccounts } from '~/composables/useMail'
import { presence } from '~/composables/useRealtime'
import { notepadOpen } from '~/composables/useUi'
import { useLootyCalendars, startOfWeek } from '~/composables/useCalendar'
import { useQuery } from '@tanstack/vue-query'
import { useAccess } from '~/composables/useAccess'
import { useWorkspace, useMyTasks, links } from '~/composables/useWorkspace'
import { usePages } from '~/composables/usePages'
import { useAuth } from '~/composables/useAuth'
import { useUi } from '~/composables/useUi'
import { useI18n } from '~/composables/useI18n'
import { signedVia } from '~/composables/useMcp'
import { motion } from '~/composables/useMotion'
import { api } from '~/composables/api'


interface Overview {
  boards: { id: string; name: string; total: number; done: number; overdue: number; due_soon: number; updated_at?: string | null }[]
  my: { open: number; overdue: number; due_week: number; completed_week: number }
  activity: { id: string; task_id: string; task_title: string; board_id: string; board_name: string; user_id: string; user_name?: string | null; activity_type: string; new_value?: any; created_at: string; via?: string | null }[]
  docs_updated_week: number
}

const { wsId, workspace, pages, member } = useWorkspace()
const { can } = useAccess(wsId)
const { data: myTasks, isLoading: loadingTasks } = useMyTasks()
const { createAndOpen } = usePages()
const { user } = useAuth()
const { createBoardOpen, openCreateTask } = useUi()

// --- Tableau de bord personnalisable ---
const dash = useDashboard(wsId)
const { layout } = dash
const customizeOpen = ref(false)
const has = (id: string) => layout.value.some((w) => w.i === id)

// --- Cours (emploi du temps relié aux documents) ---
const { current: classNow, next: classNext, now: clock } = useTodayClasses(wsId)
const { links: classLinks } = useClassLinks(wsId)
const { prefs: dashPrefs } = useMemberPrefs<{ dashboard?: { knowsClasses?: boolean } }>(wsId)
/** Ajouté volontairement : visible même sans cours (indication pour le configurer). */
const classesChosen = computed(() => !!dashPrefs.value?.dashboard?.knowsClasses)
const showClasses = computed(() => classNow.value.length > 0 || classNext.value.length > 0 || classesChosen.value)
/** Les widgets placés sur la grille (celui des cours n'a pas de case tant qu'il n'a rien à montrer). */
const shown = computed(() => layout.value.filter((w) => w.i !== 'classes' || showClasses.value))
const hm = (iso: string) => new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit' }).format(new Date(iso))
const classProgress = (e: { starts_at: string; ends_at: string }) => {
  const s = +new Date(e.starts_at), en = +new Date(e.ends_at)
  return Math.min(1, Math.max(0, (+clock.value - s) / (en - s)))
}
const minutesLeft = (e: { ends_at: string }) => Math.max(0, Math.round((+new Date(e.ends_at) - +clock.value) / 60000))
const { t, relativeTime, formatDate } = useI18n()

const { data: overview, isLoading } = useQuery({
  queryKey: computed(() => ['ws', wsId.value, 'overview']),
  queryFn: () => api<Overview>(`/api/workspaces/${wsId.value}/overview`),
  enabled: computed(() => !!wsId.value),
  staleTime: 15_000,
})

const greeting = computed(() => {
  const h = new Date().getHours()
  return t(h < 5 ? 'home.goodNight' : h < 12 ? 'home.goodMorning' : h < 18 ? 'home.goodAfternoon' : 'home.goodEvening', { name: user.value?.name?.split(' ')[0] ?? '' })
})
const today = computed(() => formatDate(new Date(), { weekday: 'long', day: 'numeric', month: 'long' }))

const stats = computed(() => [
  { key: 'open', label: t('home.stats.assigned'), value: overview.value?.my.open ?? 0, to: links.myTasks(wsId.value) },
  { key: 'overdue', label: t('home.stats.overdue'), value: overview.value?.my.overdue ?? 0, to: links.myTasks(wsId.value) },
  { key: 'week', label: t('home.stats.dueWeek'), value: overview.value?.my.due_week ?? 0, to: links.myTasks(wsId.value) },
  { key: 'done', label: t('home.stats.completedWeek'), value: overview.value?.my.completed_week ?? 0, to: links.myTasks(wsId.value) },
])

const upcoming = computed(() => (myTasks.value ?? []).slice(0, 7))
const recentlyViewed = computed(() =>
  [...(pages.data.value ?? [])].filter((p) => p.last_viewed_at).sort((a, b) => +new Date(b.last_viewed_at!) - +new Date(a.last_viewed_at!)).slice(0, 6),
)
const recentlyUpdated = computed(() =>
  [...(pages.data.value ?? [])].sort((a, b) => +new Date(b.updated_at ?? 0) - +new Date(a.updated_at ?? 0)).slice(0, 6),
)
const docTab = ref<'viewed' | 'updated'>('updated')
const touchedTab = ref(false)
watch(recentlyViewed, (v) => { if (v.length && docTab.value === 'updated' && !touchedTab.value) docTab.value = 'viewed' }, { immediate: true })
const docList = computed(() => (docTab.value === 'viewed' ? recentlyViewed.value : recentlyUpdated.value))

function activityText(a: Overview['activity'][number]) {
  switch (a.activity_type) {
    case 'create': return t('activity.created')
    case 'move_column': return t('activity.moved')
    case 'toggle_validation': return a.new_value?.is_completed ? t('activity.completed') : t('activity.reopened')
    case 'add_assignee': return t('activity.assigned')
    case 'update_title': return t('activity.renamed')
    default: return t('activity.updated')
  }
}

function dueClass(d?: string | null) {
  if (!d) return ''
  const diff = new Date(d).getTime() - Date.now()
  return diff < 0 ? 'overdue' : diff < 3 * 86400000 ? 'soon' : ''
}

// Animations d'entrée
const root = ref<HTMLElement | null>(null)
let animated = false
watch([overview, root], async () => {
  if (!overview.value || !root.value || animated) return
  animated = true
  await nextTick()
  motion.stagger(root.value.querySelectorAll('[data-reveal]'), { y: 10, each: 0.05 })
}, { immediate: true })

useHead({ title: () => t('nav.home') })

// Agenda des deux prochains jours (si l'utilisateur a des calendriers)
const calFrom = ref(startOfDay(new Date()))
const calTo = computed(() => addDays(calFrom.value, 2))
const { data: calendarsList } = useCalendars(wsId)
const { data: upcomingCal } = useCalendarEvents(wsId, calFrom, calTo)
const { hiddenIds: hiddenCals } = useCalendarPrefs(wsId)
const calColor = (id: string) => calendarsList.value?.find((c) => c.id === id)?.color ?? 'var(--accent)'
const { data: lootyCals } = useLootyCalendars(wsId)
const evColor = (id: string) => lootyCals.value?.find((c) => c.id === id)?.color ?? calColor(id)
const nextEvents = computed(() => (upcomingCal.value?.events ?? []).filter((e) => !hiddenCals.value.has(e.calendar_id) && (e.all_day || +new Date(e.ends_at) > Date.now())).slice(0, 6))
// Widgets supplémentaires
const overdueTasks = computed(() => (myTasks.value ?? []).filter((tk) => tk.due_date && new Date(tk.due_date) < new Date()).slice(0, 7))
const toApprove = computed(() => (myTasks.value ?? []).filter((tk) => tk.is_per_person && tk.assigned_to_me && !tk.done_by_me).slice(0, 7))
const favoritePages = computed(() => (pages.data.value ?? []).filter((p) => p.is_favorite).slice(0, 8))
const { notifications } = useNotifications()
const announcements = useAnnouncements(wsId, computed(() => !dash.saved.value || dash.has('announcements')))
const topAnnouncements = computed(() => announcements.list.value.filter((a) => !a.expired && a.for_me).slice(0, 4))
const unreadNotifs = computed(() => (notifications.value ?? []).filter((n) => !n.read_at).slice(0, 6))
const { data: mailAccounts } = useMailAccounts()
const { members } = useWorkspace()
const onlineMembers = computed(() => (members.data.value ?? []).filter((m) => presence.value[m.user_id] && m.user_id !== user.value?.id))
const { data: notepad } = useQuery({
  queryKey: ['notepad'],
  queryFn: () => api<{ content: string }>('/api/user/notepad', { silent: true }),
  enabled: computed(() => has('notepad')),
  staleTime: 30_000,
})
// Mini-calendrier du mois et événements où je suis mentionné (14 jours).
const monthStart = computed(() => startOfWeek(new Date(new Date().getFullYear(), new Date().getMonth(), 1)))
const monthEnd = computed(() => addDays(monthStart.value, 42))
const { data: monthEvents } = useCalendarEvents(wsId, monthStart, monthEnd)
const monthDays = computed(() => Array.from({ length: 42 }, (_, i) => addDays(monthStart.value, i)))
const dayEvents = (d: Date) => (monthEvents.value?.events ?? []).filter((e) => !hiddenCals.value.has(e.calendar_id) && sameDay(new Date(e.starts_at), d))
const myEvents = computed(() => (monthEvents.value?.events ?? [])
  .filter((e) => e.members?.includes(user.value?.id ?? '') && +new Date(e.ends_at) > Date.now() && +new Date(e.starts_at) < Date.now() + 14 * 86400000)
  .sort((a, b) => +new Date(a.starts_at) - +new Date(b.starts_at)).slice(0, 6))
const notifText = (n: { kind: string; data?: any; actor_name?: string | null }) => `${n.actor_name ?? ''} · ${t(`dashboard.notif.${n.kind}`, {})} ${n.data?.title ?? ''}`.replace(/^ · /, '')
const evTime = (e: { all_day: boolean; starts_at: string }) => {
  if (e.all_day) return t('calendar.allDay')
  const d = new Date(e.starts_at)
  const day = sameDay(d, new Date()) ? '' : `${new Intl.DateTimeFormat(undefined, { weekday: 'short' }).format(d)} `
  return day + new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit' }).format(d)
}
</script>

<template>
  <div class="page">
    <AppPageHeader :crumbs="[{ label: t('nav.home') }]">
      <AppCallButton v-if="workspace.data.value && !workspace.data.value.personal" kind="workspace" :id="wsId" :label="workspace.data.value.name" />
      <UiTooltip v-if="dash.saved.value" :text="dash.locked.value ? t('dashboard.unlock') : t('dashboard.lock')"><UiButton size="sm" variant="ghost" :icon="dash.locked.value ? Lock : LockOpen" :aria-label="dash.locked.value ? t('dashboard.unlock') : t('dashboard.lock')" :aria-pressed="dash.locked.value" data-testid="home-lock" @click="dash.setLocked(!dash.locked.value)" /></UiTooltip>
      <UiTooltip :text="t('dashboard.customize')"><UiButton size="sm" variant="ghost" :icon="LayoutGrid" :aria-label="t('dashboard.customize')" @click="customizeOpen = true" /></UiTooltip>
      <UiButton v-if="can.editTasks" size="sm" variant="primary" :icon="Plus" @click="openCreateTask()">{{ t('task.new') }}</UiButton>
    </AppPageHeader>
  
    <div ref="root" class="home">
      <div v-if="dash.saved.value" class="home-cards">
        <HomeWelcomeCard />
        <SettingsFinishSetup v-if="user?.is_super_admin" home />
      </div>
      <!-- Accueil par défaut, comme la maquette validée : salutation, puis deux colonnes calmes.
           Dès que la personne personnalise son accueil, la grille de widgets ci-dessous prend le relais. -->
      <div v-if="!dash.saved.value" class="sim">
        <header class="greet" data-reveal>
          <p class="greet-date">{{ today }}</p>
          <h1 class="greet-title">{{ greeting }}</h1>
        </header>
        <HomeWelcomeCard />
        <SettingsFinishSetup v-if="user?.is_super_admin" home />
        <section v-if="showClasses && (classNow.length || classNext.length)" class="sim-classes" data-reveal>
          <div v-for="c in [...classNow, ...classNext].slice(0, 3)" :key="c.id + c.starts_at" class="srow">
            <span class="stime">{{ hm(c.starts_at) }}</span>
            <span class="sdot" :style="{ background: c.color || 'var(--accent)' }" />
            <span class="stitle truncate">{{ c.summary }}</span>
            <span v-if="c.location" class="smeta truncate">{{ c.location }}</span>
          </div>
        </section>
        <div class="sgrid">
          <div class="scol">
            <section class="spanel home-panel home-today" data-reveal>
              <header class="spanel-h"><Sun :size="15" /><h2>{{ t('home.upcoming') }}</h2><NuxtLink :to="links.calendar(wsId)" class="smore">{{ t('home.seeCalendar') }} <ArrowRight :size="13" /></NuxtLink></header>
              <NuxtLink v-for="e in nextEvents" :key="e.id" :to="e.event_id ? `${links.calendar(wsId)}?event=${e.event_id}` : links.calendar(wsId)" class="srow">
                <span class="stime">{{ evTime(e) }}</span>
                <span class="sdot" :style="{ background: evColor(e.calendar_id) }" />
                <span class="stitle truncate">{{ e.summary }}</span>
                <span v-if="e.location" class="smeta truncate">{{ e.location }}</span>
              </NuxtLink>
              <NuxtLink v-for="tk in overdueTasks.slice(0, 3)" :key="tk.id" :to="links.task(wsId, tk.board_id, tk.id)" class="srow late">
                <span class="stime"><TaskQuickCheck :task="tk" /></span>
                <span class="stitle truncate">{{ tk.title }}</span>
                <TaskQuickDue :task="tk" late class="sdue" />
              </NuxtLink>
              <p v-if="!nextEvents.length && !overdueTasks.length" class="sempty">{{ t('home.noEvents') }}</p>
            </section>
            <section class="spanel home-panel" data-reveal>
              <header class="spanel-h"><CheckCircle2 :size="15" /><h2>{{ t('nav.myTasks') }}</h2><NuxtLink :to="links.myTasks(wsId)" class="smore">{{ t('home.seeAll') }} <ArrowRight :size="13" /></NuxtLink></header>
              <div v-if="loadingTasks" class="sbody"><div v-for="i in 3" :key="i" class="skeleton row-skel" /></div>
              <NuxtLink v-for="tk in upcoming.slice(0, 6)" v-else :key="tk.id" :to="links.task(wsId, tk.board_id, tk.id)" class="srow" :class="dueClass(tk.due_date)">
                <TaskQuickCheck :task="tk" />
                <span class="stitle truncate">{{ tk.title }}</span>
                <TaskQuickDue :task="tk" class="sdue" />
              </NuxtLink>
              <p v-if="!loadingTasks && !upcoming.length" class="sempty">{{ t('home.noTasks') }} <AppCreateButton action="task" size="sm" /></p>
            </section>
          </div>
          <div class="scol">
            <section v-if="topAnnouncements.length" class="spanel home-panel" data-reveal>
              <header class="spanel-h"><Megaphone :size="15" /><h2>{{ t('dashboard.widgets.announcements') }}</h2><NuxtLink :to="links.announcements(wsId)" class="smore">{{ t('home.seeAll') }} <ArrowRight :size="13" /></NuxtLink></header>
              <NuxtLink v-for="a in topAnnouncements.slice(0, 3)" :key="a.id" :to="links.announcements(wsId)" class="srow" :class="{ 'ann-unread': !a.read }">
                <Pin v-if="a.pinned" :size="14" class="ann-pin" /><Megaphone v-else :size="14" class="ann-pin" />
                <span class="stitle truncate">{{ a.title }}</span>
                <span class="smeta when">{{ relativeTime(a.created_at) }}</span>
              </NuxtLink>
            </section>
            <section class="spanel home-panel" data-reveal>
              <header class="spanel-h"><FileText :size="15" /><h2>{{ t('home.recentDocs') }}</h2></header>
              <NuxtLink v-for="p in docList.slice(0, 5)" :key="p.id" :to="links.doc(wsId, p.id)" class="srow">
                <span class="sicon">{{ p.icon || '' }}<FileText v-if="!p.icon" :size="15" /></span>
                <span class="stitle truncate">{{ p.title || t('docs.untitled') }}</span>
                <span class="smeta when">{{ relativeTime(docTab === 'viewed' ? p.last_viewed_at : p.updated_at) }}</span>
              </NuxtLink>
              <p v-if="!docList.length" class="sempty">{{ t('home.noDocs') }} <AppCreateButton action="doc" size="sm" /></p>
            </section>
            <section class="spanel home-panel" data-reveal>
              <header class="spanel-h"><Activity :size="15" /><h2>{{ t('home.activity') }}</h2><NuxtLink :to="`/w/${wsId}/activity`" class="smore">{{ t('home.seeAll') }} <ArrowRight :size="13" /></NuxtLink></header>
              <NuxtLink v-for="a in (overview?.activity ?? []).slice(0, 5)" :key="a.id" :to="links.task(wsId, a.board_id, a.task_id)" class="srow">
                <UiAvatar :name="a.user_name" :src="member(a.user_id)?.avatar_url" :size="22" />
                <span class="stitle truncate"><b>{{ signedVia(a.user_name ?? '', a.via) }}</b> {{ activityText(a) }} {{ a.task_title }}</span>
                <span class="smeta when">{{ relativeTime(a.created_at) }}</span>
              </NuxtLink>
              <p v-if="!overview?.activity.length" class="sempty">{{ t('home.noActivity') }}</p>
            </section>
          </div>
        </div>
      </div>
      <AppPanelGrid v-else :items="shown" :row-height="28" :locked="dash.locked.value" @change="dash.move">
        <template #default="{ item: w, stacked }">
          <section v-if="w.i === 'greeting'" class="bare hero" data-reveal>
            <template v-if="!stacked"><span class="pg-handle bare-grip" :title="t('panelGrid.move')"><GripVertical :size="14" /></span><button class="bare-x" :aria-label="t('panelGrid.remove')" :title="t('panelGrid.remove')" @click="dash.remove(w.i)"><X :size="14" /></button></template>
            <div>
              <p class="date">{{ today }}</p>
              <h1>{{ greeting }}</h1>
            </div>
          </section>

          <AppGridPanel v-else-if="w.i === 'classes'" :title="classNow.length ? t('classes.now') : t('classes.today')" :icon="GraduationCap" :fixed="stacked" class="home-panel home-classes" data-reveal @remove="dash.remove(w.i)">
            <template #actions><NuxtLink :to="links.calendar(wsId)" class="panel-link">{{ t('common.viewAll') }} <ArrowRight :size="13" /></NuxtLink></template>
            <div v-if="!classNow.length && !classNext.length" class="panel-empty">
              <GraduationCap :size="20" />
              <span v-if="classLinks?.length">{{ t('classes.noneToday') }}</span>
              <span v-else>{{ t('classes.setupHint') }} <NuxtLink :to="links.calendar(wsId)">{{ t('classes.setupLink') }}</NuxtLink></span>
            </div>
            <div v-else class="cls">
              <template v-for="c in classNow" :key="c.id + c.starts_at">
                <div class="cls-now" :style="{ '--cc': c.color || 'var(--accent)' }">
                  <p class="cls-title"><span class="sdot" /><b class="truncate" :title="c.summary">{{ c.summary }}</b></p>
                  <p class="cls-meta">
                    <span class="cls-time">{{ hm(c.starts_at) }} – {{ hm(c.ends_at) }} · {{ t('classes.left', { n: minutesLeft(c) }) }}</span>
                    <span v-if="c.location" class="cls-loc" :title="c.location"><MapPin :size="12" /><span class="truncate">{{ c.location }}</span></span>
                  </p>
                  <div class="cls-progress"><span :style="{ transform: `scaleX(${classProgress(c)})` }" /></div>
                </div>
                <template v-for="d in c.documents" :key="d.link_id">
                  <div class="srow cls-doc">
                    <NuxtLink :to="links.doc(wsId, d.id)" class="cls-doc-main"><span class="sicon">{{ d.icon || '' }}<FileText v-if="!d.icon" :size="15" /></span><span class="stitle truncate"><b>{{ d.title || t('docs.untitled') }}</b></span></NuxtLink>
                    <UiTooltip :text="t('reader.open')"><NuxtLink :to="links.read(wsId, d.id)" class="cls-read" :aria-label="t('reader.open')"><BookOpenText :size="14" /></NuxtLink></UiTooltip>
                  </div>
                  <NuxtLink v-for="s in d.children" :key="s.id" :to="links.doc(wsId, s.id)" class="srow cls-subpage" :style="{ paddingLeft: `${16 + s.depth * 18}px` }">
                    <span class="sicon">{{ s.icon || '·' }}</span><span class="stitle truncate">{{ s.title || t('docs.untitled') }}</span>
                  </NuxtLink>
                </template>
              </template>
              <template v-if="classNext.length">
                <p v-if="classNow.length" class="cls-group">{{ t('classes.after') }}</p>
                <div v-for="c in classNext" :key="c.id + c.starts_at" class="srow">
                  <span class="stime">{{ hm(c.starts_at) }}</span>
                  <span class="sdot" :style="{ background: c.color || 'var(--accent)' }" />
                  <span class="stitle truncate" :title="c.summary">{{ c.summary }}</span>
                  <span v-if="c.location" class="smeta truncate" :title="c.location">{{ c.location }}</span>
                </div>
              </template>
            </div>
          </AppGridPanel>

          <section v-else-if="w.i === 'stats'" class="bare stats home-summary" data-reveal>
            <template v-if="!stacked"><span class="pg-handle bare-grip" :title="t('panelGrid.move')"><GripVertical :size="14" /></span><button class="bare-x" :aria-label="t('panelGrid.remove')" :title="t('panelGrid.remove')" @click="dash.remove(w.i)"><X :size="14" /></button></template>
            <p class="summary">
              <template v-for="(s, i) in stats" :key="s.key">
                <span v-if="i" class="sum-sep" aria-hidden="true">·</span>
                <NuxtLink :to="s.to" class="sum-item" :class="{ 'sum-late': s.key === 'overdue' && s.value > 0 }">
                  <b class="sum-n">{{ isLoading ? '–' : s.value }}</b> {{ s.label }}
                </NuxtLink>
              </template>
            </p>
          </section>

          <AppGridPanel v-else-if="w.i === 'agenda'" :title="t('home.upcoming')" :icon="Sun" :fixed="stacked" class="home-panel home-today" data-reveal @remove="dash.remove(w.i)">
              <template #actions><NuxtLink :to="links.calendar(wsId)" class="panel-link">{{ t('common.viewAll') }} <ArrowRight :size="13" /></NuxtLink></template>
            <div v-if="!nextEvents.length && !overdueTasks.length" class="panel-empty"><CalendarDays :size="20" /><span>{{ t('home.noEvents') }}</span></div>
            <div v-else class="panel-body">
              <NuxtLink v-for="e in nextEvents" :key="e.id" :to="e.event_id ? `${links.calendar(wsId)}?event=${e.event_id}` : links.calendar(wsId)" class="task-row">
                <span class="task-due time">{{ evTime(e) }}</span>
                <span class="ev-dot" :style="{ background: evColor(e.calendar_id) }" />
                <span class="task-title truncate">{{ e.summary }}</span>
                <span v-if="e.location" class="task-board truncate"><MapPin :size="11" /> {{ e.location }}</span>
              </NuxtLink>
              <NuxtLink v-for="tk in overdueTasks.slice(0, 3)" :key="tk.id" :to="links.task(wsId, tk.board_id, tk.id)" class="task-row late">
                <span class="task-due time"><TaskQuickCheck :task="tk" /></span>
                <span class="task-title truncate">{{ tk.title }}</span>
                <TaskQuickDue :task="tk" late class="task-due overdue" />
              </NuxtLink>
            </div>
          </AppGridPanel>

          <AppGridPanel v-else-if="w.i === 'myTasks' || w.i === 'overdue' || w.i === 'toApprove'" class="home-panel" :title="t(`dashboard.widgets.${w.i}`)" :icon="w.i === 'overdue' ? AlertTriangle : w.i === 'toApprove' ? BadgeCheck : CircleUserRound" :fixed="stacked" data-reveal @remove="dash.remove(w.i)">
              <template #actions><NuxtLink :to="links.myTasks(wsId)" class="panel-link">{{ t('common.viewAll') }} <ArrowRight :size="13" /></NuxtLink></template>
            <div v-if="loadingTasks" class="panel-body"><div v-for="i in 3" :key="i" class="skeleton row-skel" /></div>
            <div v-else-if="!(w.i === 'overdue' ? overdueTasks : w.i === 'toApprove' ? toApprove : upcoming).length" class="panel-empty">
              <CheckCircle2 :size="20" /><span>{{ t(`dashboard.empty.${w.i}`) }}</span>
            </div>
            <div v-else class="panel-body">
              <NuxtLink v-for="tk in (w.i === 'overdue' ? overdueTasks : w.i === 'toApprove' ? toApprove : upcoming)" :key="tk.id" :to="links.task(wsId, tk.board_id, tk.id)" class="task-row">
                <TaskQuickCheck :task="tk" />
                <TaskPriorityIcon :priority="tk.priority" :size="14" />
                <span class="task-title truncate">{{ tk.title }}</span>
                <span class="task-board truncate">{{ tk.board_name }} · {{ tk.column_name }}</span>
                <TaskQuickDue :task="tk" class="task-due" :class="dueClass(tk.due_date)" />
              </NuxtLink>
            </div>
          </AppGridPanel>

          <AppGridPanel v-else-if="w.i === 'docs'" class="home-panel" :title="t('nav.docs')" :icon="FileText" :fixed="stacked" data-reveal @remove="dash.remove(w.i)">
              <template #actions><UiSegmented v-model="docTab" :options="[{ value: 'viewed', label: t('home.recentlyViewed') }, { value: 'updated', label: t('home.recentlyUpdated') }]" @update:model-value="touchedTab = true" /></template>
            <div v-if="!docList.length" class="panel-empty">
              <FileText :size="20" /><span>{{ t('home.noDocs') }}</span>
              <UiButton v-if="can.editDocs" size="sm" :icon="Plus" @click="createAndOpen()">{{ t('docs.new') }}</UiButton>
            </div>
            <div v-else class="panel-body">
              <NuxtLink v-for="p in docList" :key="p.id" :to="links.doc(wsId, p.id)" class="doc-row">
                <span class="doc-icon">{{ p.icon || '' }}<FileText v-if="!p.icon" :size="15" /></span>
                <span class="truncate doc-title">{{ p.title || t('docs.untitled') }}</span>
                <span class="doc-meta">
                  <UiAvatar v-if="docTab === 'updated' && p.updated_by" :name="member(p.updated_by)?.name" :src="member(p.updated_by)?.avatar_url" :size="16" />
                  <span class="when">{{ relativeTime(docTab === 'viewed' ? p.last_viewed_at : p.updated_at) }}</span>
                </span>
              </NuxtLink>
            </div>
          </AppGridPanel>

          <AppGridPanel v-else-if="w.i === 'favorites'" class="home-panel" :title="t('dashboard.widgets.favorites')" :icon="Star" :fixed="stacked" data-reveal @remove="dash.remove(w.i)">
            <div v-if="!favoritePages.length" class="panel-empty"><Star :size="20" /><span>{{ t('dashboard.empty.favorites') }}</span></div>
            <div v-else class="panel-body">
              <NuxtLink v-for="p in favoritePages" :key="p.id" :to="links.doc(wsId, p.id)" class="doc-row">
                <span class="doc-icon">{{ p.icon || '' }}<FileText v-if="!p.icon" :size="15" /></span>
                <span class="truncate doc-title">{{ p.title || t('docs.untitled') }}</span>
              </NuxtLink>
            </div>
          </AppGridPanel>

          <AppGridPanel v-else-if="w.i === 'announcements'" class="home-panel" :title="t('dashboard.widgets.announcements')" :icon="Megaphone" :fixed="stacked" data-reveal @remove="dash.remove(w.i)">
            <template #actions><NuxtLink :to="links.announcements(wsId)" class="panel-link">{{ t('common.viewAll') }} <ArrowRight :size="13" /></NuxtLink></template>
            <div v-if="!topAnnouncements.length" class="panel-empty"><Megaphone :size="20" /><span>{{ t('dashboard.empty.announcements') }}</span></div>
            <div v-else class="panel-body">
              <NuxtLink v-for="a in topAnnouncements" :key="a.id" :to="links.announcements(wsId)" class="task-row" :class="{ 'ann-unread': !a.read }">
                <Pin v-if="a.pinned" :size="13" class="ann-pin" /><Megaphone v-else :size="13" class="ann-pin" />
                <span class="task-title truncate">{{ a.title }}</span>
                <span v-if="a.poll && !a.poll.closed" class="ann-poll">{{ a.poll.my_votes.length ? t('polls.voted') : t('polls.toVote') }}</span>
                <span class="task-due when">{{ relativeTime(a.created_at) }}</span>
              </NuxtLink>
            </div>
          </AppGridPanel>

          <AppGridPanel v-else-if="w.i === 'inbox'" class="home-panel" :title="t('dashboard.widgets.inbox')" :icon="InboxIcon" :fixed="stacked" data-reveal @remove="dash.remove(w.i)">
              <template #actions><NuxtLink :to="links.inbox(wsId)" class="panel-link">{{ t('common.viewAll') }} <ArrowRight :size="13" /></NuxtLink></template>
            <div v-if="!unreadNotifs.length" class="panel-empty"><InboxIcon :size="20" /><span>{{ t('dashboard.empty.inbox') }}</span></div>
            <div v-else class="panel-body">
              <NuxtLink v-for="n in unreadNotifs" :key="n.id" :to="links.inbox(wsId)" class="task-row">
                <UiAvatar :name="n.actor_name ?? undefined" :size="18" />
                <span class="task-title truncate">{{ notifText(n) }}</span>
                <span class="task-due when">{{ relativeTime(n.created_at) }}</span>
              </NuxtLink>
            </div>
          </AppGridPanel>

          <AppGridPanel v-else-if="w.i === 'notepad'" class="home-panel" :title="t('notepad.title')" :icon="NotebookPen" :fixed="stacked" data-reveal @remove="dash.remove(w.i)">
              <template #actions><button class="panel-link" @click="notepadOpen = true">{{ t('common.open') }} <ArrowRight :size="13" /></button></template>
            <div v-if="!notepad?.content" class="panel-empty"><NotebookPen :size="20" /><span>{{ t('notepad.placeholder') }}</span></div>
            <DocViewer v-else :html="notepad.content" size="sm" class="np-preview" />
          </AppGridPanel>

          <AppGridPanel v-else-if="w.i === 'mail'" class="home-panel" :title="t('nav.mail')" :icon="Mail" :fixed="stacked" data-reveal @remove="dash.remove(w.i)">
              <template #actions><NuxtLink :to="links.mail(wsId)" class="panel-link">{{ t('common.viewAll') }} <ArrowRight :size="13" /></NuxtLink></template>
            <div v-if="!mailAccounts?.length" class="panel-empty"><Mail :size="20" /><span>{{ t('dashboard.empty.mail') }}</span></div>
            <div v-else class="panel-body">
              <NuxtLink v-for="a in mailAccounts" :key="a.id" :to="links.mail(wsId, a.id)" class="task-row">
                <Mail :size="14" class="faint" />
                <span class="task-title truncate">{{ a.label }}</span>
                <span class="task-due" :class="{ soon: a.unread }">{{ a.unread ? t('dashboard.unread', { n: a.unread }) : t('dashboard.upToDate') }}</span>
              </NuxtLink>
            </div>
          </AppGridPanel>

          <AppGridPanel v-else-if="w.i === 'online'" class="home-panel" :title="t('dashboard.widgets.online')" :icon="Users" :fixed="stacked" data-reveal @remove="dash.remove(w.i)">
            <div v-if="!onlineMembers.length" class="panel-empty"><Users :size="20" /><span>{{ t('dashboard.empty.online') }}</span></div>
            <div v-else class="panel-body online">
              <NuxtLink v-for="m in onlineMembers" :key="m.user_id" :to="`/w/${wsId}/activity?user=${m.user_id}`" class="task-row">
                <UiAvatar :name="m.name" :src="m.avatar_url" :size="22" online />
                <span class="task-title truncate">{{ m.name }}</span>
                <span class="task-board truncate">{{ presence[m.user_id]?.location }}</span>
              </NuxtLink>
            </div>
          </AppGridPanel>

          <AppGridPanel v-else-if="w.i === 'month'" class="home-panel" :title="formatDate(new Date(), { month: 'long', year: 'numeric' })" :icon="CalendarRange" :fixed="stacked" data-reveal @remove="dash.remove(w.i)">
              <template #actions><NuxtLink :to="links.calendar(wsId)" class="panel-link">{{ t('common.viewAll') }} <ArrowRight :size="13" /></NuxtLink></template>
            <div class="mini">
              <NuxtLink v-for="d in monthDays" :key="+d" :to="links.calendar(wsId)" class="mini-day" :class="{ out: d.getMonth() !== new Date().getMonth(), today: sameDay(d, new Date()) }">
                <span>{{ d.getDate() }}</span>
                <span class="mini-dots"><i v-for="e in dayEvents(d).slice(0, 3)" :key="e.id" :style="{ background: evColor(e.calendar_id) }" /></span>
              </NuxtLink>
            </div>
          </AppGridPanel>

          <AppGridPanel v-else-if="w.i === 'myEvents'" class="home-panel" :title="t('dashboard.widgets.myEvents')" :icon="CalendarHeart" :fixed="stacked" data-reveal @remove="dash.remove(w.i)">
            <div v-if="!myEvents.length" class="panel-empty"><CalendarHeart :size="20" /><span>{{ t('dashboard.empty.myEvents') }}</span></div>
            <div v-else class="panel-body">
              <NuxtLink v-for="e in myEvents" :key="e.id" :to="`${links.calendar(wsId)}?event=${e.event_id}`" class="task-row">
                <span class="ev-dot" :style="{ background: evColor(e.calendar_id) }" />
                <span class="task-title truncate">{{ e.summary }}</span>
                <span class="task-due">{{ evTime(e) }}</span>
              </NuxtLink>
            </div>
          </AppGridPanel>

          <HomeInsight v-else-if="parseInsightWidget(w.i)" class="home-panel" :widget="parseInsightWidget(w.i)!" :fixed="stacked" data-reveal @remove="dash.remove(w.i)" />

          <AppGridPanel v-else-if="w.i === 'boards'" class="home-panel" :title="t('nav.boards')" :icon="Kanban" :fixed="stacked" data-reveal @remove="dash.remove(w.i)">
              <template #actions><UiButton v-if="can.manageBoards" size="xs" variant="ghost" :icon="Plus" @click="createBoardOpen = true">{{ t('board.new') }}</UiButton></template>
            <div v-if="!overview?.boards.length" class="panel-empty"><Kanban :size="20" /><span>{{ t('board.noBoards') }}</span></div>
            <div v-else class="boards">
              <NuxtLink v-for="b in overview.boards" :key="b.id" :to="links.board(wsId, b.id)" class="board-row">
                <div class="board-top">
                  <span class="board-name truncate">{{ b.name }}</span>
                  <span class="board-pct tabular">{{ b.total ? Math.round((b.done / b.total) * 100) : 0 }}%</span>
                </div>
                <div class="bar"><div class="bar-fill" :style="{ width: `${b.total ? (b.done / b.total) * 100 : 0}%` }" /></div>
                <div class="board-meta">
                  <span>{{ t('home.boardOpen', { count: b.total - b.done }) }}</span>
                  <span v-if="b.overdue" class="overdue">· {{ t('home.boardOverdue', { count: b.overdue }) }}</span>
                  <span v-else-if="b.due_soon" class="soon">· {{ t('home.boardDueSoon', { count: b.due_soon }) }}</span>
                </div>
              </NuxtLink>
            </div>
          </AppGridPanel>

          <AppGridPanel v-else-if="w.i === 'activity'" class="home-panel" :title="t('home.activity')" :icon="Activity" :fixed="stacked" data-reveal @remove="dash.remove(w.i)">
              <template #actions><NuxtLink :to="`/w/${wsId}/activity`" class="panel-link">{{ t('common.viewAll') }} <ArrowRight :size="13" /></NuxtLink></template>
            <div v-if="!overview?.activity.length" class="panel-empty"><Activity :size="20" /><span>{{ t('home.noActivity') }}</span></div>
            <ol v-else class="feed">
              <li v-for="a in overview.activity" :key="a.id" class="feed-item">
                <UiAvatar :name="a.user_name" :src="member(a.user_id)?.avatar_url" :size="20" />
                <span class="feed-text">
                  <strong>{{ signedVia(a.user_name ?? '', a.via) }}</strong> {{ activityText(a) }}
                  <NuxtLink :to="links.task(wsId, a.board_id, a.task_id)" class="feed-link">{{ a.task_title }}</NuxtLink>
                  <span class="faint"> · {{ a.board_name }}</span>
                </span>
                <time class="feed-time when">{{ relativeTime(a.created_at) }}</time>
              </li>
            </ol>
          </AppGridPanel>
        </template>
      </AppPanelGrid>
    </div>
    <HomeCustomize v-model:open="customizeOpen" />
  </div>
</template>

<style scoped>
/* Cours en cours : un panneau comme les autres (en-tête, rangées), le cours en tête avec sa progression,
   ses documents en rangées, puis la suite de la journée. Le corps défile dans la case ; tout se raccourcit en largeur. */
.cls { container: cls / inline-size; }
.cls-now { padding: 4px 16px 14px; }
.cls-title { display: flex; align-items: center; gap: 8px; margin: 0; min-width: 0; font-family: var(--font-display); font-size: 18px; line-height: 1.3; color: var(--text); }
.cls-title .sdot { background: var(--cc); }
.cls-title b { font-weight: var(--h-w, 650); min-width: 0; }
.cls-meta { display: flex; align-items: center; gap: 6px 14px; flex-wrap: wrap; margin: 4px 0 0 16px; min-width: 0; font-size: var(--fs-sm); color: var(--text-2); }
.cls-time { font-variant-numeric: tabular-nums; white-space: nowrap; }
.cls-loc { display: inline-flex; align-items: center; gap: 4px; min-width: 0; max-width: 100%; color: var(--text-3); }
.cls-loc svg { flex: none; }
.cls-progress { height: 3px; margin: 10px 0 0 16px; border-radius: 2px; background: color-mix(in srgb, var(--cc) 20%, transparent); overflow: hidden; }
.cls-progress span { display: block; height: 100%; background: var(--cc); transform-origin: left; transition: transform 1s linear; }
.srow.cls-doc { padding-top: 0; padding-bottom: 0; padding-right: 8px; }
.cls-doc-main { display: flex; align-items: center; gap: 10px; flex: 1; min-width: 0; padding: 10px 0; color: var(--text); }
.cls-doc:hover, a.cls-subpage:hover { background: var(--bg-hover); }
.cls-read { display: inline-grid; place-items: center; padding: 4px; border-radius: var(--r-sm); color: var(--text-3); }
.cls-read:hover { color: var(--text); background: var(--bg-active, var(--bg-hover)); }
.srow.cls-subpage { padding-top: 6px; padding-bottom: 6px; border-top: 0; font-size: var(--fs-sm); color: var(--text-2); }
.cls-subpage:hover { color: var(--text); }
.cls-group { margin: 0; padding: 12px 16px 4px; border-top: 1px solid var(--border); font-size: var(--fs-xs); font-weight: 600; letter-spacing: .04em; text-transform: uppercase; color: var(--text-3); }
.cls-group + .srow { border-top: 0; }
@container cls (max-width: 360px) {
  .cls .smeta { display: none; }
  .cls-meta { margin-left: 0; }
  .cls-progress { margin-left: 0; }
}
.ev-dot { width: 8px; height: 8px; border-radius: 50%; flex-shrink: 0; }
.home { flex: 1; overflow-y: auto; padding: 32px 40px 64px; }
.home > * { max-width: 1120px; margin-left: auto; margin-right: auto; }
.hero .date { margin: 0; color: var(--text-2); font-size: var(--fs-sm); text-transform: capitalize; }
.hero h1 { margin: 4px 0 0; font-family: var(--font-display); font-size: 32px; font-weight: var(--h-w, 700); letter-spacing: var(--h-ls, -0.02em); line-height: 1.15; }
.home-summary { display: flex; align-items: center; }

.bare { position: relative; height: 100%; overflow-y: auto; }
.bare-grip, .bare-x { position: absolute; top: 2px; opacity: 0; transition: opacity var(--dur-fast); color: var(--text-3); z-index: 1; }
.bare-grip { right: 30px; cursor: grab; padding: 4px; }
.bare-x { right: 4px; padding: 4px; border-radius: var(--r-xs); }
.bare-x:hover { color: var(--text); background: var(--bg-hover); }
.bare:hover .bare-grip, .bare:hover .bare-x { opacity: 1; }
@media (pointer: coarse) { .bare-grip, .bare-x { opacity: .6; } }
.hero { padding: 4px 0 4px; }
.np-preview { padding: 10px 16px; max-height: 220px; overflow: hidden; }
.mini { display: grid; grid-template-columns: repeat(7, 1fr); gap: 2px; }
.mini-day { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 4px 0; border-radius: var(--r-sm); font-size: var(--fs-sm); font-variant-numeric: tabular-nums; }
.mini-day:hover { background: var(--bg-hover); }
.mini-day.out { color: var(--text-4); }
.mini-day.today span:first-child { background: var(--accent); color: var(--text-on-accent); border-radius: 999px; padding: 0 6px; }
.mini-dots { display: flex; gap: 2px; height: 5px; }
.mini-dots i { width: 5px; height: 5px; border-radius: 50%; }
.summary { margin: 0; display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 10px; color: var(--text-2); font-size: var(--fs-md); }
.sum-item { color: var(--text-2); }
.sum-item:hover { color: var(--text); }
.sum-n { font-family: var(--font-mono); font-weight: 500; color: var(--text); }
.sum-sep { color: var(--text-4); }
.sum-late, .sum-late .sum-n { color: var(--red); }

/* Panneaux de la grille personnalisée : même style que l'accueil par défaut (.spanel). */
.home :deep(.home-panel) { border-radius: var(--r-md); background: var(--bg-card); box-shadow: var(--shadow-card); border: 1px solid var(--border); }
.home :deep(.home-panel .gp-head) { padding: 10px 10px 10px 16px; }
.home :deep(.home-panel .gp-head h3) { font-family: var(--font-display); font-size: 16px; font-weight: 600; color: var(--text); }
.home :deep(.home-panel .gp-ic) { color: var(--text-2); }
.home :deep(.home-panel .gp-body) { padding: 0; }
.home :deep(.home-panel .gp-body) > * { border-top: 1px solid var(--border); }
.panel-link { display: inline-flex; align-items: center; gap: 4px; color: var(--text-2); font-size: var(--fs-sm); }
.panel-link:hover { color: var(--text); }
.panel-body { padding: 0; }
.panel-empty { display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 28px 16px 32px; color: var(--text-3); text-align: center; }
.row-skel { height: 32px; margin: 4px 8px; }

.task-row, .doc-row {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 40px;
  padding: 0 16px;
  border-top: 1px solid var(--border);
  font-size: var(--fs-md);
  transition: background var(--dur-fast);
}
.panel-body > :first-child { border-top: 0; }
.task-row:hover, .doc-row:hover { background: var(--bg-hover); }
.task-title, .doc-title { flex: 1; min-width: 0; }
.task-board { color: var(--text-3); font-size: var(--fs-sm); max-width: 40%; }
.task-due { font-size: var(--fs-sm); color: var(--text-2); font-variant-numeric: tabular-nums; flex: none; }
.task-due.time { order: -1; flex: none; min-width: 92px; white-space: nowrap; font-family: var(--font-mono); font-size: var(--fs-xs, 12px); }
.overdue { color: var(--red) !important; }
.soon { color: var(--orange) !important; }
.doc-icon { width: 18px; display: grid; place-items: center; color: var(--text-3); flex: none; }
.doc-meta { display: flex; align-items: center; gap: 6px; color: var(--text-3); font-size: var(--fs-sm); flex: none; }

.boards { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); column-gap: 24px; }
.board-row { padding: 10px 16px; border-top: 1px solid var(--border); transition: background var(--dur-fast); }
.board-row:hover { background: var(--bg-hover); }
.board-top { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.board-name { font-weight: 500; }
.board-pct { color: var(--text-2); font-family: var(--font-mono); font-size: var(--fs-xs, 12px); }
.bar { height: 4px; border-radius: 4px; background: var(--bg-active); margin: 8px 0 6px; overflow: hidden; }
.bar-fill { height: 100%; border-radius: 4px; background: var(--accent); transition: width 0.8s var(--ease-out); }
.board-meta { font-size: var(--fs-sm); color: var(--text-3); }

.feed { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
.feed-item { display: flex; align-items: flex-start; gap: 10px; padding: 10px 16px; border-top: 1px solid var(--border); font-size: var(--fs-md); }
.feed-item:first-child { border-top: 0; }
.feed-text { flex: 1; min-width: 0; color: var(--text-2); line-height: 1.45; }
.feed-text strong { color: var(--text); font-weight: 500; }
.feed-link { color: var(--text); font-weight: 500; }
.feed-link:hover { text-decoration: underline; }
.when { font-family: var(--font-mono); }
.feed-time { color: var(--text-3); font-size: var(--fs-sm); flex: none; }

@media (max-width: 1023px) {
  .home { padding: 24px 20px 48px; }
}
@media (max-width: 639px) {
  .home { padding: 18px 14px 32px; }
  .hero h1 { font-size: 26px; }
  .task-board { display: none; }
}
.ann-pin { color: var(--text-3); flex: none; }
.ann-poll { font-size: var(--fs-xs, 11px); padding: 1px 6px; border-radius: 99px; background: var(--bg-hover); color: var(--text-2); flex: none; }
.ann-unread .task-title { font-weight: 600; }

/* ----- Accueil par défaut (maquette validée) ----- */
.home-cards { display: grid; gap: 16px; }
.home-cards:not(:empty) { margin-bottom: 16px; }
.ann-unread .stitle { font-weight: 600; }
.sim { display: grid; gap: 20px; max-width: 1040px; }
.greet-date { margin: 0 0 4px; font-size: var(--fs-md); color: var(--text-2); text-transform: capitalize; }
.greet-title { margin: 0; font-family: var(--font-display); font-size: 32px; line-height: 1.1; font-weight: 650; letter-spacing: -0.02em; color: var(--text); }
.sgrid { display: grid; grid-template-columns: 1.25fr 1fr; gap: 18px; align-items: start; }
.scol { display: grid; gap: 18px; min-width: 0; }
.spanel, .sim-classes { background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--r-md); box-shadow: var(--shadow-card); overflow: hidden; min-width: 0; }
.spanel-h { display: flex; align-items: center; gap: 8px; padding: 12px 16px; color: var(--text-2); }
.spanel-h h2 { margin: 0; font-family: var(--font-display); font-size: 16px; font-weight: 600; color: var(--text); }
.smore { margin-left: auto; display: inline-flex; align-items: center; gap: 4px; font-size: var(--fs-sm); color: var(--text-2); }
.smore:hover { color: var(--text); }
.srow { display: flex; align-items: center; gap: 10px; padding: 10px 16px; border-top: 1px solid var(--border); font-size: var(--fs-md); color: var(--text); min-width: 0; }
.sim-classes .srow:first-child { border-top: 0; }
a.srow:hover { background: var(--bg-hover); }
.stime { flex: none; min-width: 44px; font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text-2); display: inline-flex; white-space: nowrap; }
.sdot { flex: none; width: 8px; height: 8px; border-radius: 50%; }
.stitle { flex: 1; min-width: 0; }
.stitle b { font-weight: 600; }
.smeta { flex: none; margin-left: auto; max-width: 45%; font-size: var(--fs-sm); color: var(--text-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.srow.late .sdue { color: var(--red); font-weight: 600; }
.sdue { flex: none; margin-left: auto; display: inline-flex; align-items: center; gap: 4px; font-size: var(--fs-sm); color: var(--text-2); }
.srow.soon .sdue { color: var(--orange); font-weight: 600; }
.srow.overdue .sdue { color: var(--red); font-weight: 600; }
.sicon { flex: none; width: 18px; display: inline-grid; place-items: center; color: var(--text-2); }
.sempty { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; margin: 0; padding: 14px 16px; border-top: 1px solid var(--border); font-size: var(--fs-md); color: var(--text-3); }
.sbody { display: grid; gap: 8px; padding: 10px 16px; }
@media (max-width: 899px) { .sgrid { grid-template-columns: minmax(0, 1fr); } }
</style>
