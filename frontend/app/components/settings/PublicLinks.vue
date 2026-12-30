<script setup lang="ts">
import { BookCheck, FileOutput, Globe, PanelsTopLeft, PowerOff, Link2, Copy, Ban, ExternalLink } from 'lucide-vue-next'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'
import { links } from '~/composables/useWorkspace'
import { confirmDialog } from '~/composables/useConfirm'
import { toast } from '~/composables/useToast'

/** Liens publics (documents publiés) et liens d'invitation actifs — instance ou espace. */
const props = defineProps<{ wsId?: string }>()
const { t, relativeTime, formatDate } = useI18n()
const qc = useQueryClient()
interface Links {
  portals: { id: string; title: string; icon: string | null; url: string; access: 'link' | 'password' | 'accounts'; workspace_id: string; workspace_name: string; published_at: string; published_by: string | null }[]
  /** Documents de cet espace en ligne dans les portails d'autres espaces. */
  shown_elsewhere: { kind: 'page' | 'study'; source_id: string; title: string; portal_id: string; portal_title: string; workspace_name: string; access: 'link' | 'password' | 'accounts' }[]
  pages: { id: string; title: string; icon: string | null; url: string; workspace_id: string; workspace_name: string; updated_at: string; updated_by: string | null }[]
  invites: { id: string; workspace_id: string; workspace_name: string; role: string; role_name: string | null; expires_at: string | null; max_uses: number | null; uses: number; created_at: string; created_by: string | null }[]
}
const endpoint = computed(() => (props.wsId ? `/api/workspaces/${props.wsId}/admin/public-links` : '/api/admin/insights/public-links'))
const { data } = useQuery({ queryKey: computed(() => ['public-links', endpoint.value]), queryFn: () => api<Links>(endpoint.value) })
const refresh = () => qc.invalidateQueries({ queryKey: ['public-links', endpoint.value] })
function openUrl(u: string) { window.open(u, '_blank', 'noopener') }
function copy(u: string) { navigator.clipboard.writeText(u); toast.success(t('common.linkCopied')) }
async function unpublish(p: Links['pages'][number]) {
  if (!(await confirmDialog({ title: t('links.unpublishTitle', { title: p.title || t('docs.untitled') }), message: t('links.unpublishHint'), danger: true, confirmLabel: t('links.unpublish') }))) return
  if (props.wsId) await api(`/api/workspaces/${props.wsId}/pages/${p.id}/share`, { method: 'DELETE' })
  else await api(`/api/admin/insights/public-links/${p.id}`, { method: 'DELETE' })
  refresh()
}
async function cut(p: Links['portals'][number]) {
  if (!(await confirmDialog({ title: t('portal.access.cutTitle'), message: t('portal.access.cutMessage'), danger: true, confirmLabel: t('portal.links.cut') }))) return
  await api(props.wsId ? `/api/workspaces/${props.wsId}/portals/${p.id}/cut` : `/api/admin/portals/${p.id}/cut`, { method: 'POST' })
  refresh()
}
async function withdraw(d: Links['shown_elsewhere'][number]) {
  if (!(await confirmDialog({ title: t('portal.showing.withdrawTitle', { title: d.portal_title || t('portal.untitled') }), message: t('portal.showing.withdrawMessage'), danger: true, confirmLabel: t('portal.showing.withdraw') }))) return
  await api(`/api/workspaces/${props.wsId}/portals/${d.portal_id}/withdraw`, { method: 'POST', body: { kind: d.kind, source_id: d.source_id } })
  toast.success(t('portal.showing.withdrawn'))
  refresh()
}
async function revoke(i: Links['invites'][number]) {
  if (props.wsId) await api(`/api/workspaces/${props.wsId}/invites/${i.id}`, { method: 'DELETE' })
  else await api(`/api/admin/insights/invites/${i.id}`, { method: 'DELETE' })
  refresh()
}
</script>

<template>
  <SettingsSection :title="t('portal.links.title')" :description="t('portal.links.hint')">
    <div v-for="p in data?.portals ?? []" :key="p.id" class="lk">
      <span class="lk-ic"><PanelsTopLeft :size="15" /></span>
      <div class="lk-body">
        <NuxtLink :to="`/w/${p.workspace_id}/doc/${p.id}`" class="lk-title truncate">{{ p.icon ? p.icon + ' ' : '' }}{{ p.title || t('portal.untitled') }}</NuxtLink>
        <div class="lk-meta truncate">{{ wsId ? '' : p.workspace_name + ' · ' }}{{ t(`portal.links.mode.${p.access}`) }} · {{ t('portal.links.published', { time: relativeTime(p.published_at), name: p.published_by ?? '?' }) }}</div>
      </div>
      <UiButton size="sm" variant="ghost" :icon="ExternalLink" :aria-label="t('common.open')" @click="openUrl(p.url)" />
      <UiButton size="sm" variant="ghost" :icon="Copy" :aria-label="t('common.copy')" @click="copy(p.url)" />
      <UiButton size="sm" variant="ghost" :icon="PowerOff" @click="cut(p)">{{ t('portal.links.cut') }}</UiButton>
    </div>
    <p v-if="data && !data.portals.length" class="lk-empty"><PanelsTopLeft :size="16" /> {{ t('portal.links.none') }}</p>
  </SettingsSection>
  <SettingsSection v-if="data?.shown_elsewhere.length" :title="t('portal.links.elsewhere')" :description="t('portal.links.elsewhereHint')">
    <div v-for="d in data.shown_elsewhere" :key="`${d.portal_id}-${d.source_id}`" class="lk" data-testid="shown-elsewhere">
      <span class="lk-ic"><component :is="d.kind === 'study' ? BookCheck : FileOutput" :size="15" /></span>
      <div class="lk-body">
        <NuxtLink :to="d.kind === 'study' ? links.studySet(wsId!, d.source_id) : links.doc(wsId!, d.source_id)" class="lk-title truncate">{{ d.title || t('docs.untitled') }}</NuxtLink>
        <div class="lk-meta">{{ t('portal.links.inPortal', { title: d.portal_title || t('portal.untitled'), space: d.workspace_name }) }} · {{ t(`portal.links.mode.${d.access}`) }}</div>
      </div>
      <UiButton size="sm" variant="danger" @click="withdraw(d)">{{ t('portal.showing.withdraw') }}</UiButton>
    </div>
  </SettingsSection>
  <SettingsSection :title="t('links.pages')" :description="t('links.pagesHint')">
    <div v-for="p in data?.pages ?? []" :key="p.id" class="lk">
      <span class="lk-ic"><Globe :size="15" /></span>
      <div class="lk-body">
        <NuxtLink :to="`/w/${p.workspace_id}/doc/${p.id}`" class="lk-title truncate">{{ p.icon ? p.icon + ' ' : '' }}{{ p.title || t('docs.untitled') }}</NuxtLink>
        <div class="lk-meta truncate">{{ wsId ? '' : p.workspace_name + ' · ' }}{{ t('links.updated', { time: relativeTime(p.updated_at), name: p.updated_by ?? '?' }) }}</div>
      </div>
      <UiButton size="sm" variant="ghost" :icon="ExternalLink" :aria-label="t('common.open')" @click="openUrl(p.url)" />
      <UiButton size="sm" variant="ghost" :icon="Copy" :aria-label="t('common.copy')" @click="copy(p.url)" />
      <UiButton size="sm" variant="ghost" :icon="Ban" @click="unpublish(p)">{{ t('links.unpublish') }}</UiButton>
    </div>
    <p v-if="data && !data.pages.length" class="lk-empty"><Globe :size="16" /> {{ t('links.noPages') }}</p>
  </SettingsSection>
  <SettingsSection :title="t('links.invites')" :description="t('links.invitesHint')">
    <div v-for="i in data?.invites ?? []" :key="i.id" class="lk">
      <span class="lk-ic"><Link2 :size="15" /></span>
      <div class="lk-body">
        <div class="lk-title truncate">{{ wsId ? '' : i.workspace_name + ' · ' }}{{ i.role_name ?? t(`roles.${i.role}`) }}</div>
        <div class="lk-meta truncate">
          {{ t('settings.members.createdBy', { name: i.created_by ?? '?', time: relativeTime(i.created_at) }) }} ·
          {{ i.expires_at ? t('settings.members.expires', { date: formatDate(i.expires_at) }) : t('settings.members.noExpiry') }} ·
          {{ i.max_uses ? t('settings.members.uses', { uses: i.uses, max: i.max_uses }) : t('settings.members.usesUnlimited', { uses: i.uses }) }}
        </div>
      </div>
      <UiButton size="sm" variant="ghost" :icon="Ban" @click="revoke(i)">{{ t('common.revoke') }}</UiButton>
    </div>
    <p v-if="data && !data.invites.length" class="lk-empty"><Link2 :size="16" /> {{ t('settings.members.noInvites') }}</p>
  </SettingsSection>
</template>

<style scoped>
.lk { display: flex; align-items: center; gap: 10px; padding: 10px 16px; }
.lk + .lk { border-top: 1px solid var(--border); }
.lk-ic { width: 28px; height: 28px; border-radius: var(--r-sm); display: grid; place-items: center; background: var(--bg-hover); color: var(--text-2); flex-shrink: 0; }
.lk-body { flex: 1; min-width: 0; }
.lk-title { font-weight: 500; display: block; color: var(--text); }
.lk-meta { font-size: var(--fs-sm); color: var(--text-2); }
.lk-empty { display: flex; align-items: center; gap: 8px; padding: 16px; margin: 0; color: var(--text-2); }
</style>
