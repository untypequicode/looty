<script setup lang="ts">
import { MessageSquare, MoreHorizontal, Pencil, Trash2, RotateCcw, ArrowRight, CircleCheck, CircleDot, UserPlus, UserMinus, Tag, Paperclip, Plus, Type, AlignLeft, Signal, CalendarDays, ListTree } from 'lucide-vue-next'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import type { Board, BoardGithub, TaskActivity, TaskComment } from '~/types'
import type { MenuItem } from '~/components/ui/Menu.vue'
import { api } from '~/composables/api'
import { useWorkspace } from '~/composables/useWorkspace'
import { useAuth } from '~/composables/useAuth'
import { useI18n } from '~/composables/useI18n'
import { signedVia } from '~/composables/useMcp'
import { confirmDialog } from '~/composables/useConfirm'

const props = defineProps<{ taskId: string; board: Board; canWrite: boolean; repo?: BoardGithub }>()
// Mode lecture : ni nouveau commentaire, ni modification (les lecteurs peuvent commenter sinon).
const { member, isAdmin } = useWorkspace()
const { user } = useAuth()
const { t, relativeTime, formatDateTime } = useI18n()
const qc = useQueryClient()

const commentsKey = computed(() => ['comments', props.taskId])
const { data: comments } = useQuery({ queryKey: commentsKey, queryFn: () => api<TaskComment[]>(`/api/boards/tasks/${props.taskId}/comments`) })
const { data: activities } = useQuery({
  queryKey: computed(() => ['activities', props.taskId]),
  queryFn: () => api<TaskActivity[]>(`/api/boards/tasks/${props.taskId}/activities`),
})

const showHistory = ref(true)

type Entry = { kind: 'comment'; at: string; c: TaskComment } | { kind: 'activity'; at: string; a: TaskActivity }
const entries = computed<Entry[]>(() => {
  const list: Entry[] = (comments.value ?? []).map((c) => ({ kind: 'comment', at: c.created_at, c }))
  if (showHistory.value) list.push(...(activities.value ?? []).map((a) => ({ kind: 'activity' as const, at: a.created_at, a })))
  return list.sort((x, y) => +new Date(x.at) - +new Date(y.at))
})

const colName = (id?: string) => props.board.columns.find((c) => c.id === id)?.name ?? '?'
const labelName = (id?: string) => props.board.labels.find((l) => l.id === id)?.name ?? '?'

function describe(a: TaskActivity): { icon: any; text: string } {
  const nv = a.new_value ?? {}
  const ov = a.old_value ?? {}
  switch (a.activity_type) {
    case 'create': return { icon: Plus, text: t('history.created') }
    case 'create_issue': return { icon: CircleDot, text: t('history.issueCreated', { number: nv.number ?? '' }) }
    case 'move_column': return { icon: ArrowRight, text: t('history.moved', { from: colName(ov.column_id), to: colName(nv.column_id) }) }
    case 'toggle_validation': return nv.is_completed ? { icon: CircleCheck, text: t('history.completed') } : { icon: CircleDot, text: t('history.reopened') }
    case 'add_assignee': return { icon: UserPlus, text: t('history.assigned', { name: member(nv.user_id)?.name ?? '?' }) }
    case 'remove_assignee': return { icon: UserMinus, text: t('history.unassigned', { name: member(ov.user_id)?.name ?? '?' }) }
    case 'add_label': return { icon: Tag, text: t('history.labelAdded', { name: labelName(nv.label_id) }) }
    case 'remove_label': return { icon: Tag, text: t('history.labelRemoved', { name: labelName(ov.label_id) }) }
    case 'upload_attachment': return { icon: Paperclip, text: t('history.attached', { name: nv.filename ?? '' }) }
    case 'update_title': return { icon: Type, text: t('history.renamed', { title: nv.title ?? '' }) }
    case 'update_description': return { icon: AlignLeft, text: t('history.description') }
    case 'set_parent': return { icon: ListTree, text: nv.title ? t('history.parentSet', { title: nv.title }) : t('history.parentRemoved') }
    case 'update_priority': return { icon: Signal, text: t('history.priority', { p: t(`priority.${nv.priority ?? 0}`) }) }
    case 'update_due_date': return { icon: CalendarDays, text: nv.due_date ? t('history.due', { date: formatDateTime(nv.due_date) }) : t('history.dueRemoved') }
    default: return { icon: CircleDot, text: t('history.updated') }
  }
}
const restorable = (a: TaskActivity) => props.canWrite && ['update_title', 'update_description'].includes(a.activity_type)

async function restore(a: TaskActivity) {
  if (!(await confirmDialog({ title: t('history.restoreTitle'), message: t('history.restoreMessage'), confirmLabel: t('history.restore') }))) return
  await api(`/api/boards/tasks/${props.taskId}/activities/${a.id}/restore`, { method: 'POST' })
}

// --- Composer ---
const draft = ref('')
const sending = ref<'looty' | 'github' | null>(null)
const composer = ref<{ clear: () => void } | null>(null)
async function send(github = false) {
  if (!draft.value.trim() || sending.value) return
  sending.value = github ? 'github' : 'looty'
  try {
    const c = await api<TaskComment>(`/api/boards/tasks/${props.taskId}/comments`, { method: 'POST', body: { content: draft.value, github } })
    qc.setQueryData<TaskComment[]>(commentsKey.value, (old) => (old && !old.some((x) => x.id === c.id) ? [...old, c] : old))
    draft.value = ''
    composer.value?.clear()
  } catch { /* `api` a déjà affiché l'erreur ; le brouillon reste */ } finally {
    sending.value = null
  }
}

// --- Édition ---
const editing = ref<string | null>(null)
const editDraft = ref('')
async function saveEdit(c: TaskComment) {
  const updated = await api<TaskComment>(`/api/boards/tasks/${props.taskId}/comments/${c.id}`, { method: 'PUT', body: { content: editDraft.value } })
  qc.setQueryData<TaskComment[]>(commentsKey.value, (old) => old?.map((x) => (x.id === c.id ? updated : x)))
  editing.value = null
}
async function remove(c: TaskComment) {
  if (!(await confirmDialog({ title: t('comments.deleteTitle'), danger: true, confirmLabel: t('common.delete') }))) return
  await api(`/api/boards/tasks/${props.taskId}/comments/${c.id}`, { method: 'DELETE' })
  qc.setQueryData<TaskComment[]>(commentsKey.value, (old) => old?.filter((x) => x.id !== c.id))
}
const menus = ref<Record<string, boolean>>({})
const author = (c: TaskComment) => member(c.user_id)?.name ?? c.github_login ?? t('common.unknown')
function commentMenu(c: TaskComment): MenuItem[] {
  if (c.github_url && props.repo) return []
  const mine = c.user_id === user.value?.id
  return [
    ...(mine ? [{ label: t('common.edit'), icon: Pencil, onSelect: () => { editing.value = c.id; editDraft.value = c.content } }] : []),
    ...(mine || isAdmin.value ? [{ label: t('common.delete'), icon: Trash2, danger: true, onSelect: () => remove(c) }] : []),
  ]
}
</script>

<template>
  <section class="act tp-section">
    <header class="act-head tp-section-h">
      <MessageSquare :size="15" />
      <h3 class="act-title tp-section-title">{{ t('comments.activity') }}</h3>
      <span v-if="comments?.length" class="act-count tp-count">{{ comments.length }}</span>
      <span class="spacer" />
      <label class="act-toggle"><UiSwitch v-model="showHistory" /> {{ t('comments.showHistory') }}</label>
    </header>

    <div v-if="!comments" class="act-skel"><span class="skeleton" /><span class="skeleton" /></div>
    <ol v-else-if="entries.length" class="act-list">
      <li v-for="e in entries" :key="e.kind + (e.kind === 'comment' ? e.c.id : e.a.id)" :class="['act-item', 'tp-row', e.kind]">
        <template v-if="e.kind === 'activity'">
          <span class="act-icon"><component :is="describe(e.a).icon" :size="12" /></span>
          <span class="act-text">
            <strong>{{ signedVia(member(e.a.user_id)?.name ?? t('common.unknown'), e.a.via) }}</strong> {{ describe(e.a).text }}
          </span>
          <UiTooltip v-if="restorable(e.a)" :text="t('history.restore')">
            <button class="act-restore" :aria-label="t('history.restore')" @click="restore(e.a)"><RotateCcw :size="12" /></button>
          </UiTooltip>
          <time class="act-time" :title="formatDateTime(e.a.created_at)">{{ relativeTime(e.a.created_at) }}</time>
        </template>
        <div v-else class="comment">
          <div class="comment-head">
            <UiAvatar :name="author(e.c)" :src="member(e.c.user_id)?.avatar_url" :size="22" />
            <strong>{{ author(e.c) }}</strong>
            <a v-if="e.c.github_url" class="comment-gh" :href="e.c.github_url" target="_blank" rel="noopener" :title="t('github.openOnGithub')" :aria-label="t('github.openOnGithub')"><CircleDot :size="12" aria-hidden="true" /> GitHub</a>
            <span v-if="e.c.updated_at !== e.c.created_at" class="comment-edited">{{ t('comments.edited') }}</span>
            <span class="spacer" />
            <time class="act-time" :title="formatDateTime(e.c.created_at)">{{ relativeTime(e.c.created_at) }}</time>
            <UiMenu v-if="commentMenu(e.c).length" v-model:open="menus[e.c.id]" :items="commentMenu(e.c)" placement="bottom-end">
              <button class="comment-more" :aria-label="t('common.more')"><MoreHorizontal :size="14" /></button>
            </UiMenu>
          </div>
          <div v-if="editing === e.c.id" class="comment-edit">
            <EditorLite v-model="editDraft" autofocus submit-on-enter @submit="saveEdit(e.c)" />
            <div class="comment-edit-actions">
              <UiButton size="xs" variant="ghost" @click="editing = null">{{ t('common.cancel') }}</UiButton>
              <UiButton size="xs" variant="primary" @click="saveEdit(e.c)">{{ t('common.save') }}</UiButton>
            </div>
          </div>
          <DocViewer v-else :html="e.c.content" size="sm" class="comment-body" />
        </div>
      </li>
    </ol>
    <p v-else class="act-empty tp-empty">{{ t('comments.empty') }}</p>

    <div class="composer">
      <UiAvatar :name="user?.name" :src="user?.avatar_url" :size="24" />
      <div class="composer-box">
        <EditorLite ref="composer" v-model="draft" :placeholder="t('comments.placeholder')" submit-on-enter @submit="send()" />
        <div class="composer-actions">
          <span class="composer-hint"><UiKbd :keys="['mod', 'enter']" /></span>
          <UiButton v-if="repo" size="xs" :icon="CircleDot" :disabled="!draft.trim() || sending === 'looty'" :loading="sending === 'github'" @click="send(true)">{{ t('github.reply') }}</UiButton>
          <UiButton size="xs" variant="primary" :disabled="!draft.trim() || sending === 'github'" :loading="sending === 'looty'" @click="send()">{{ t('comments.send') }}</UiButton>
        </div>
        <p v-if="repo && draft.trim()" class="composer-note">{{ t(repo.private ? 'github.replyHint' : 'github.replyHintPublic', { repo: repo.repo }) }}</p>
      </div>
    </div>
  </section>
</template>

<style scoped>
/* Activité comme le panneau Activité du simulateur : carte calme, lignes fines, heure en mono à droite. */
.act { background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--r-md); box-shadow: var(--shadow-card); overflow: hidden; }
.act-head { display: flex; align-items: center; gap: 8px; min-height: 44px; padding: 6px 12px 6px 16px; color: var(--text-2); }
.act-title { margin: 0; font-family: var(--font-display); font-size: 16px; font-weight: var(--colh-w, 600); color: var(--text); }
.act-count { font-family: var(--font-mono); font-size: var(--fs-xs); color: var(--text-2); font-variant-numeric: tabular-nums; }
.act-toggle { display: flex; align-items: center; gap: 8px; font-size: var(--fs-sm); color: var(--text-2); cursor: pointer; }
.act-skel { display: flex; flex-direction: column; gap: 8px; padding: 12px 16px; border-top: 1px solid var(--border); }
.act-skel .skeleton { display: block; height: 18px; }
.act-skel .skeleton + .skeleton { width: 60%; }
.act-list { list-style: none; margin: 0; padding: 0; }
.act-item { border-top: 1px solid var(--border); }
.act-item.activity { display: flex; align-items: center; gap: 10px; min-height: 38px; padding: 6px 16px; }
.act-icon { width: 22px; height: 22px; border-radius: 50%; flex: none; display: grid; place-items: center; background: var(--bg-elevated); color: var(--text-2); box-shadow: 0 0 0 1px var(--border); }
.act-text { flex: 1; min-width: 0; color: var(--text-2); font-size: var(--fs-md); line-height: 1.45; }
.act-text strong { color: var(--text); font-weight: 600; }
.act-time { flex: none; font-family: var(--font-mono); font-size: var(--fs-xs); color: var(--text-2); white-space: nowrap; font-variant-numeric: tabular-nums; }
.act-restore { width: 22px; height: 22px; display: grid; place-items: center; border-radius: var(--r-xs); color: var(--text-2); }
.act-restore:hover { background: var(--bg-hover); color: var(--text); }
.comment { padding: 10px 12px 12px 16px; }
.comment-head { display: flex; align-items: center; gap: 8px; font-size: var(--fs-md); margin-bottom: 4px; }
.comment-head strong { font-weight: 600; }
.comment-gh { display: inline-flex; align-items: center; gap: 4px; padding: 1px 7px; border: 1px solid var(--border-strong); border-radius: var(--r-full); color: var(--text-2); font-size: var(--fs-xs); }
.comment-gh:hover { background: var(--bg-hover); color: var(--text); }
.comment-gh:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 1px; }
.comment-edited { font-size: var(--fs-sm); color: var(--text-2); }
.comment-body { padding-left: 30px; }
.comment-edit { padding-left: 30px; }
.comment-more { width: 22px; height: 22px; display: grid; place-items: center; border-radius: var(--r-xs); color: var(--text-2); opacity: 0; }
.comment:hover .comment-more, .comment-more:focus-visible, .comment-more[aria-expanded='true'] { opacity: 1; }
.comment-more:hover { background: var(--bg-hover); color: var(--text); }
.comment-edit-actions { display: flex; justify-content: flex-end; gap: 6px; margin-top: 8px; }
.act-empty { margin: 0; padding: 12px 16px; border-top: 1px solid var(--border); color: var(--text-2); font-size: var(--fs-md); }
.composer { display: flex; gap: 10px; padding: 12px 16px; border-top: 1px solid var(--border); }
.composer-box {
  flex: 1; min-width: 0; padding: 8px 10px; border-radius: var(--r-sm); background: var(--bg-input);
  border: 1px solid var(--border-strong); transition: border-color var(--dur-fast), box-shadow var(--dur-fast);
}
.composer-box:focus-within { border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
.composer-actions { display: flex; align-items: center; justify-content: flex-end; gap: 8px; margin-top: 6px; }
.composer-hint { color: var(--text-3); }
.composer-note { margin: 6px 0 0; color: var(--text-2); font-size: var(--fs-sm); line-height: 1.45; }
@media (pointer: coarse) { .comment-more { opacity: 1; } }
</style>
