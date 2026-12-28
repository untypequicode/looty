<script setup lang="ts">
import { Check, Download, FilePlus2, MessageSquareText, Trash2 } from 'lucide-vue-next'
import { useQuery } from '@tanstack/vue-query'
import { portalKeys, type Portal, type PortalMessage } from '~/composables/usePortal'
import { api } from '~/composables/api'
import { confirmDialog } from '~/composables/useConfirm'
import { fileSize } from '~/composables/useProjects'
import { toast } from '~/composables/useToast'
import { useI18n } from '~/composables/useI18n'

/** Ce que les visiteurs envoient (ADR 0028) : commentaires à valider, contributions à lire. Rien ne sort sans un clic ici. */
const props = defineProps<{ wsId: string; portal: Portal; canEdit: boolean; setOptions: (o: { comments?: boolean; contributions?: boolean }) => Promise<unknown>; approve: (id: string) => Promise<unknown>; remove: (id: string) => Promise<unknown> }>()
const { t, relativeTime } = useI18n()
const base = computed(() => `/api/workspaces/${props.wsId}/portals/${props.portal.id}/messages`)
const { data, isError, refetch } = useQuery({
  queryKey: computed(() => [...portalKeys.one(props.wsId, props.portal.id), 'messages']),
  queryFn: () => api<PortalMessage[]>(base.value, { silent: true }),
})
const waiting = computed(() => (data.value ?? []).filter((m) => !m.approved))
const shown = computed(() => (data.value ?? []).filter((m) => m.approved))
const groups = computed(() => [{ id: 'waiting', list: waiting.value }, { id: 'shown', list: shown.value }].filter((g) => g.list.length))
const busy = ref<string | null>(null)
async function run(key: string, f: () => Promise<unknown>, done?: string) {
  busy.value = key
  try { await f(); if (done) toast.success(t(done)) } catch { /* message déjà montré */ } finally { busy.value = null }
}
const accept = (m: PortalMessage) => run(m.id, () => props.approve(m.id), m.file ? 'portal.messages.added' : 'portal.messages.approved')
async function drop(m: PortalMessage) {
  if (await confirmDialog({ title: t('portal.messages.deleteTitle'), message: t(m.file ? 'portal.messages.deleteFile' : 'portal.messages.deleteMessage'), confirmLabel: t('common.delete'), danger: true })) await run(m.id, () => props.remove(m.id))
}
</script>

<template>
  <div class="ms">
    <section class="ms-set">
      <label class="ms-line"><UiSwitch :model-value="portal.comments" :disabled="!portal.can_publish || busy === 'comments'" :label="t('portal.messages.comments')" data-testid="portal-comments" @update:model-value="(v: boolean) => run('comments', () => setOptions({ comments: v }), 'portal.access.saved')" /><span><b>{{ t('portal.messages.comments') }}</b><small>{{ t('portal.messages.commentsHint') }}</small></span></label>
      <label class="ms-line"><UiSwitch :model-value="portal.contributions" :disabled="!portal.can_publish || busy === 'contributions'" :label="t('portal.messages.contributions')" data-testid="portal-contributions" @update:model-value="(v: boolean) => run('contributions', () => setOptions({ contributions: v }), 'portal.access.saved')" /><span><b>{{ t('portal.messages.contributions') }}</b><small>{{ t('portal.messages.contributionsHint') }}</small></span></label>
    </section>
    <UiEmpty v-if="isError" :title="t('portal.messages.failed')"><UiButton @click="refetch()">{{ t('portal.publishing.retry') }}</UiButton></UiEmpty>
    <div v-else-if="!data" class="skeleton" style="height: 120px" />
    <UiEmpty v-else-if="!data.length" :icon="MessageSquareText" :title="t('portal.messages.none')" :description="t('portal.messages.noneHint')" />
    <section v-for="g in groups" :key="g.id">
      <h2>{{ t(`portal.messages.${g.id}`) }} <span class="ms-n">{{ g.list.length }}</span></h2>
      <ul class="ms-list">
        <li v-for="m in g.list" :key="m.id" data-testid="portal-message">
          <p class="ms-who"><b>{{ m.author || t('portal.messages.anonymous') }}</b> <span>{{ m.kind === 'comment' ? t('portal.messages.on', { title: m.document ?? t('portal.visits.gone') }) : t('portal.messages.sent') }}, {{ relativeTime(m.at) }}</span></p>
          <p v-if="m.body" class="ms-body">{{ m.body }}</p>
          <a v-if="m.file" class="ms-file" :href="`${base}/${m.id}/file`" download><Download :size="15" aria-hidden="true" /> {{ m.file.name }} <small>{{ fileSize(m.file.size) }}</small></a>
          <div v-if="canEdit" class="ms-do">
            <UiButton v-if="!m.approved && m.kind === 'comment'" size="sm" variant="primary" :icon="Check" :loading="busy === m.id" @click="accept(m)">{{ t('portal.messages.approve') }}</UiButton>
            <UiButton v-else-if="m.file" size="sm" :icon="FilePlus2" :loading="busy === m.id" @click="accept(m)">{{ t('portal.messages.add') }}</UiButton>
            <UiButton size="sm" variant="ghost" :icon="Trash2" :disabled="busy === m.id" @click="drop(m)">{{ t('common.delete') }}</UiButton>
          </div>
        </li>
      </ul>
    </section>
    <p v-if="waiting.some((m) => m.file)" class="ms-care">{{ t('portal.messages.care') }}</p>
  </div>
</template>

<style scoped>
.ms { display: flex; flex-direction: column; gap: 28px; max-width: 720px; }
.ms h2 { margin: 0 0 10px; font-size: 15px; font-weight: 600; }
.ms-n { color: var(--text-2); font-weight: 400; }
.ms-set { display: flex; flex-direction: column; gap: 14px; }
.ms-line { display: flex; align-items: flex-start; gap: 12px; }
.ms-line b { display: block; font-weight: 600; }
.ms small { color: var(--text-2); font-size: var(--fs-sm); }
.ms-list { list-style: none; margin: 0; padding: 0; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); }
.ms-list li { padding: 14px 16px; }
.ms-list li + li { border-top: 1px solid var(--border); }
.ms-list p { margin: 0; }
.ms-who { overflow-wrap: anywhere; }
.ms-who span { color: var(--text-2); font-size: var(--fs-sm); }
.ms .ms-body { margin-top: 6px; white-space: pre-line; overflow-wrap: anywhere; line-height: 1.55; font-size: var(--fs-lg); }
.ms-file { display: inline-flex; align-items: center; gap: 8px; min-height: 32px; margin-top: 6px; color: var(--accent-text); font-weight: 500; overflow-wrap: anywhere; }
.ms-file svg { flex: none; }
.ms-file:focus-visible { outline: none; border-radius: var(--r-sm); box-shadow: 0 0 0 2px var(--border-focus); }
.ms-do { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 12px; }
.ms-care { margin: 0; color: var(--text-2); font-size: var(--fs-sm); }
</style>
