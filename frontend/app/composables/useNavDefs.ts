import { computed, type Ref } from 'vue'
import {
  Bot, Home, Inbox, CircleUserRound, FileText, CalendarDays, Mail, Waypoints, Trash2, History, GraduationCap, FolderCode, HardDrive, PenTool, Megaphone, BookCheck,
} from 'lucide-vue-next'
import { links, useWorkspace } from './useWorkspace'
import { useAccess } from './useAccess'
import { useNotifications } from './useNotifications'
import { useAnnouncements } from './useAnnouncements'
import { useMailAccounts, mailUnread } from './useMail'
import { useMoodle } from './useMoodle'
import { translate as t } from './useI18n'
import type { NavDef } from './useSidebarLayout'

/** Écrans de l'espace : la barre latérale et la palette de commandes lisent la même liste. */
export function useNavDefs(wsId: Ref<string>): Record<string, NavDef> {
  const { pages, isGuest, role } = useWorkspace(wsId)
  const { can } = useAccess(wsId)
  const { unread } = useNotifications()
  const isMember = computed(() => role.value != null && !isGuest.value)
  const announcements = useAnnouncements(wsId, isMember)
  const { data: mailAccounts } = useMailAccounts()
  const { data: moodleInfo } = useMoodle(wsId, isMember)
  // Documents : le rôle les montre, ou des pages sont partagées individuellement (invités, rôles sans documents).
  const seesSomeDocs = computed(() => can.value.seeDocs || isGuest.value || (pages.data.value?.length ?? 0) > 0)
  const always = () => true
  return {
    home: { icon: Home, label: () => t('nav.home'), to: () => links.home(wsId.value), exact: true, main: always },
    inbox: { icon: Inbox, label: () => t('nav.inbox'), to: () => links.inbox(wsId.value), badge: () => unread.value || undefined, main: always },
    announcements: { icon: Megaphone, label: () => t('announcements.title'), to: () => links.announcements(wsId.value), badge: () => announcements.unread.value || undefined, when: () => !isGuest.value },
    myTasks: { icon: CircleUserRound, label: () => t('nav.myTasks'), to: () => links.myTasks(wsId.value), main: always, when: () => can.value.seeBoards },
    calendar: { icon: CalendarDays, label: () => t('calendar.title'), to: () => links.calendar(wsId.value), main: always, when: () => !isGuest.value },
    mail: { icon: Mail, label: () => t('nav.mail'), to: () => links.mail(wsId.value), badge: () => mailUnread(mailAccounts.value) || undefined, main: () => !!mailAccounts.value?.length, when: () => !isGuest.value },
    moodle: { icon: GraduationCap, label: () => t('nav.moodle'), to: () => links.moodle(wsId.value), main: always, when: () => !isGuest.value && !!moodleInfo.value?.url },
    study: { icon: BookCheck, label: () => t('nav.study'), to: () => links.study(wsId.value), when: () => !isGuest.value },
    assistant: { icon: Bot, label: () => t('nav.aiAssistant'), to: () => links.assistant(wsId.value), when: () => !isGuest.value },
    projects: { icon: FolderCode, label: () => t('projects.title'), to: () => `/w/${wsId.value}/projects`, when: () => !isGuest.value && can.value.seeDocs },
    drive: { icon: HardDrive, label: () => t('drive.title'), to: () => `/w/${wsId.value}/drive`, when: () => !isGuest.value && can.value.seeDocs },
    docs: { icon: FileText, label: () => t('nav.allDocs'), to: () => links.docs(wsId.value), exact: true, when: () => seesSomeDocs.value },
    canvas: { icon: PenTool, label: () => t('canvas.section'), to: () => `/w/${wsId.value}/canvas`, when: () => seesSomeDocs.value },
    graph: { icon: Waypoints, label: () => t('graph.title'), to: () => `/w/${wsId.value}/graph`, when: () => !isGuest.value },
    activity: { icon: History, label: () => t('feed.title'), to: () => `/w/${wsId.value}/activity`, hiddenInV1: true, when: () => !isGuest.value },
    trash: { icon: Trash2, label: () => t('trash.title'), to: () => `/w/${wsId.value}/trash`, hiddenInV1: true, when: () => !isGuest.value },
  }
}
