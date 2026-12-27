<script setup lang="ts">
import { PenLine, Globe, Users, Check, X, CheckCircle2, CircleSlash, Clock, FileQuestion } from 'lucide-vue-next'
import { api } from '~/composables/api'
import { links } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'
import { workspacePreamble } from '~/editor/mathScope'
import { setDiagramStyleSettings, type DiagramStyleSettings } from '~/editor/diagramStyles'
import type { Portal, PortalPreview } from '~/composables/usePortal'
import type { Publication, WriteAgreement } from '~/composables/useMcp'

/**
 * Page ouverte par le lien qu'un client MCP donne à la personne (ADR 0027) : `write`, accord d'écriture dans un
 * espace pour une durée ; `publish`, accord pour un texte précis sur une page publique, ou pour la publication d'un
 * portail (ADR 0028), avec son aperçu de publication habituel. Souvent lue sur un téléphone, par quelqu'un qui ne connaît que le nom de son outil.
 */
definePageMeta({ layout: 'default' })
const route = useRoute()
const { t, formatDateTime, relativeTime } = useI18n()
const publish = route.params.kind === 'publish'
const base = `/api/mcp/${publish ? 'publications' : 'agreements'}/${route.params.id}`

const write = ref<WriteAgreement | null>(null)
const text = ref<Publication | null>(null)
/** Portail à publier : son état, et ce que l'aperçu montre (repris tel quel par la publication). */
const portal = ref<Portal | null>(null)
const shown = ref<{ exclude: string[]; digest: string } | null>(null)
const body = useTemplateRef<{ refresh: () => Promise<void> }>('body')
const missing = ref(false)
const busy = ref<'accept' | 'refuse' | 'stop' | null>(null)
const DURATIONS = [{ value: 15, label: 'm15' }, { value: 60, label: 'h1' }, { value: 240, label: 'h4' }, { value: 1440, label: 'h24' }] as const
const minutes = ref<number>(60)
const view = ref<'preview' | 'source'>('preview')

const item = computed(() => (publish ? text.value : write.value))
const status = computed(() => item.value?.status ?? null)
/** Texte ajouté à la fin, passage corrigé, ou page récrite. */
const change = computed(() => (text.value?.kind === 'page_edit' ? 'edit' : text.value?.kind === 'page_replace' ? 'replace' : 'append'))
const names = computed(() => ({ client: item.value?.client ?? '', workspace: item.value?.workspace ?? '', page: text.value?.title || t('docs.untitled') }))

const portalBase = (p: Publication) => `/api/workspaces/${p.workspace_id}/portals/${p.target_id}`
const previewPortal = (exclude: string[]) => api<PortalPreview>(`${portalBase(text.value!)}/preview`, { method: 'POST', body: { exclude }, silent: true })

async function load() {
  if (!['write', 'publish'].includes(String(route.params.kind))) { missing.value = true; return }
  try {
    if (publish) {
      const p = await api<Publication>(base, { silent: true })
      if (p.kind === 'portal') {
        if (p.status === 'pending' || p.status === 'accepted') portal.value = await api<Portal>(portalBase(p), { silent: true })
        text.value = p
        return
      }
      // Mêmes formules et diagrammes que dans la page : réglages de l'espace.
      const [latex, styles] = await Promise.all([
        api<{ preamble?: string }>(`/api/workspaces/${p.workspace_id}/latex`, { silent: true }).catch(() => null),
        api<DiagramStyleSettings>(`/api/workspaces/${p.workspace_id}/diagram-styles`, { silent: true }).catch(() => undefined),
      ])
      workspacePreamble.value = latex?.preamble ?? ''
      setDiagramStyleSettings(styles)
      text.value = p
    } else write.value = await api<WriteAgreement>(base, { silent: true })
  } catch (e: any) {
    if ((e?.status ?? e?.statusCode) !== 401) missing.value = true
  }
}
async function answer(action: 'accept' | 'refuse' | 'stop') {
  if (busy.value) return
  busy.value = action
  try {
    const r = await api<any>(`${base}/${action}`, { method: 'POST', body: action !== 'accept' ? {} : !publish ? { minutes: minutes.value } : portal.value ? shown.value! : {} })
    if (publish) {
      // L'adresse et l'état en ligne sont ceux d'après la publication.
      if (portal.value && r.status === 'accepted') portal.value = await api<Portal>(portalBase(text.value!), { silent: true }).catch(() => portal.value)
      text.value = { ...text.value!, status: r.status }
    }
    else write.value = r
  } catch {
    // `api` a montré l'erreur ; l'état affiché est relu (déjà répondu ailleurs, expiré…).
    await load()
    await body.value?.refresh()
  } finally { busy.value = null }
}
// Accord en cours : la page dit « terminé » à l'heure, sans rechargement.
let timer: ReturnType<typeof setTimeout> | undefined
watch(write, (a) => {
  clearTimeout(timer)
  if (a?.status === 'active' && a.expires_at) timer = setTimeout(load, Math.max(1000, +new Date(a.expires_at) - Date.now() + 1000))
})
onMounted(load)
onBeforeUnmount(() => { clearTimeout(timer); workspacePreamble.value = '' })

const done = computed(() => {
  const n = names.value
  switch (status.value) {
    case 'active': return { icon: CheckCircle2, ok: true, title: t('mcp.ask.activeTitle', n), sub: t('mcp.ask.activeSub', { ...n, time: formatDateTime(write.value?.expires_at) }) }
    case 'accepted': return portal.value ? { icon: CheckCircle2, ok: true, title: t('mcp.ask.portalDone'), sub: t('mcp.ask.portalDoneSub') } : { icon: CheckCircle2, ok: true, title: t(`mcp.ask.${change.value}.done`), sub: t('mcp.ask.publishedSub') }
    case 'refused': return { icon: CircleSlash, title: t('mcp.ask.refusedTitle'), sub: text.value?.kind === 'portal' ? t('mcp.ask.portalRefusedSub') : publish ? t('mcp.ask.publishRefusedSub') : t('mcp.ask.refusedSub', n) }
    case 'stopped': return { icon: CircleSlash, title: t('mcp.ask.stoppedTitle'), sub: t('mcp.ask.stoppedSub', n) }
    // Une demande restée sans réponse, ou un accord arrivé à sa fin.
    case 'expired': return write.value?.expires_at
      ? { icon: Clock, title: t('mcp.ask.endedTitle'), sub: t('mcp.ask.stoppedSub', n) }
      : { icon: Clock, title: t('mcp.ask.expiredTitle'), sub: t('mcp.ask.expiredSub', n) }
    default: return null
  }
})
useHead({ title: () => (missing.value ? t('mcp.ask.missingTitle') : done.value?.title ?? (!item.value ? 'Looty' : publish ? t(portal.value ? 'mcp.ask.portalTitle' : `mcp.ask.${change.value}.title`, names.value) : t('mcp.ask.writeTitle', names.value))) })
</script>

<template>
  <AuthShell :width="publish && status === 'pending' ? 680 : 460" class="ag" aria-live="polite">
    <template v-if="missing">
      <FileQuestion :size="28" class="ag-icon" aria-hidden="true" />
      <h1 class="entry-title">{{ t('mcp.ask.missingTitle') }}</h1>
      <p class="entry-sub">{{ t('mcp.ask.missingSub') }}</p>
      <UiButton variant="ghost" size="lg" block to="/">{{ t('common.backHome') }}</UiButton>
    </template>

    <div v-else-if="!item" class="skeleton" style="height: 260px" />

    <template v-else-if="done">
      <component :is="done.icon" :size="28" class="ag-icon" :class="{ ok: done.ok }" aria-hidden="true" />
      <h1 class="entry-title">{{ done.title }}</h1>
      <p class="entry-sub">{{ done.sub }}</p>
      <UiButton v-if="status === 'active'" size="lg" block :loading="busy === 'stop'" @click="answer('stop')">{{ t('mcp.ask.stopNow') }}</UiButton>
      <UiButton v-if="portal && status === 'accepted' && portal.url" variant="primary" size="lg" block :to="portal.url" target="_blank" external>{{ t('mcp.ask.portalOpen') }}</UiButton>
      <UiButton v-else-if="publish && status === 'accepted'" variant="primary" size="lg" block :to="links.doc(item.workspace_id, text!.target_id)">{{ t('mcp.ask.openPage') }}</UiButton>
      <UiButton class="ag-more" variant="ghost" size="lg" block :to="links.settings(item.workspace_id, 'mcp')">{{ t('mcp.ask.settings') }}</UiButton>
    </template>

    <template v-else-if="write">
      <PenLine :size="28" class="ag-icon" aria-hidden="true" />
      <h1 class="entry-title">{{ t('mcp.ask.writeTitle', names) }}</h1>
      <p class="entry-sub">{{ t('mcp.ask.writeSub', names) }}</p>
      <fieldset class="ag-duration">
        <legend>{{ t('mcp.ask.duration') }}</legend>
        <label v-for="d in DURATIONS" :key="d.value" :class="{ on: minutes === d.value }"><input v-model="minutes" type="radio" name="minutes" :value="d.value"> {{ t(`mcp.ask.${d.label}`) }}</label>
      </fieldset>
      <p class="ag-lead">{{ t('mcp.ask.can') }}</p>
      <ul class="ag-list">
        <li v-for="k in ['canPages', 'canProjects', 'canTasks', 'canEvents', 'canPortals']" :key="k"><Check :size="16" class="yes" aria-hidden="true" /> {{ t(`mcp.ask.${k}`) }}</li>
      </ul>
      <p class="ag-never"><X :size="16" aria-hidden="true" /> {{ t('mcp.ask.cannot') }}</p>
      <div class="ag-actions">
        <UiButton variant="primary" size="lg" block :loading="busy === 'accept'" :disabled="!!busy" data-testid="agree" @click="answer('accept')">{{ t('mcp.ask.accept') }}</UiButton>
        <UiButton size="lg" block :loading="busy === 'refuse'" :disabled="!!busy" @click="answer('refuse')">{{ t('mcp.ask.refuse') }}</UiButton>
      </div>
      <p class="ag-note">{{ t('mcp.ask.anytime') }}</p>
    </template>

    <template v-else-if="text && portal">
      <h1 class="entry-title">{{ t('mcp.ask.portalTitle', names) }}</h1>
      <p class="entry-sub">{{ t('mcp.ask.portalSub', names) }}
        <NuxtLink class="ag-see" :to="`/w/${text.workspace_id}/portal/${text.target_id}`" target="_blank">{{ t('mcp.ask.portalSee') }}</NuxtLink></p>
      <PortalPublishPreview ref="body" v-model:shown="shown" :portal="portal" :preview="previewPortal" />
      <div class="ag-actions row">
        <UiButton variant="primary" size="lg" block :loading="busy === 'accept'" :disabled="!!busy || !shown" data-testid="publish" @click="answer('accept')">{{ t('mcp.ask.portalPublish') }}</UiButton>
        <UiButton size="lg" block :loading="busy === 'refuse'" :disabled="!!busy" @click="answer('refuse')">{{ t('mcp.ask.refuse') }}</UiButton>
      </div>
      <p class="ag-note">{{ t('mcp.ask.portalBy', { time: relativeTime(text.expires_at) }) }}</p>
    </template>

    <template v-else-if="text">
      <h1 class="entry-title">{{ t(`mcp.ask.${change}.title`, names) }}</h1>
      <p class="entry-sub">{{ t(`mcp.ask.${change}.sub`, names) }}</p>
      <p class="ag-public" :class="{ warn: text.share_token }">
        <component :is="text.share_token ? Globe : Users" :size="18" aria-hidden="true" />
        <span>{{ text.share_token ? t('mcp.ask.publicWarning') : t('mcp.ask.notPublic') }}
          <a v-if="text.share_token" :href="`/public/${text.share_token}`" target="_blank" rel="noopener">{{ t('mcp.ask.publicSee') }}</a></span>
      </p>
      <template v-if="change === 'edit'">
        <p class="ag-lead">{{ t('mcp.ask.edit.before') }}</p>
        <div class="ag-text ag-before" tabindex="0"><pre>{{ text.removed }}</pre></div>
        <p class="ag-lead">{{ t(text.text?.trim() ? 'mcp.ask.edit.after' : 'mcp.ask.edit.nothing') }}</p>
      </template>
      <template v-if="text.text?.trim()">
      <UiSegmented v-model="view" size="md" class="ag-view" :aria-label="t('mcp.ask.view')" :options="[{ value: 'preview', label: t('mcp.ask.preview') }, { value: 'source', label: t('mcp.ask.source') }]" />
      <div class="ag-text" tabindex="0" data-testid="proposed-text">
        <DocViewer v-if="view === 'preview'" :html="text.html ?? null" />
        <pre v-else>{{ text.text }}</pre>
      </div>
      </template>
      <div class="ag-actions row">
        <UiButton variant="primary" size="lg" block :loading="busy === 'accept'" :disabled="!!busy" data-testid="publish" @click="answer('accept')">{{ t(`mcp.ask.${change}.do`) }}</UiButton>
        <UiButton size="lg" block :loading="busy === 'refuse'" :disabled="!!busy" @click="answer('refuse')">{{ t('mcp.ask.refuse') }}</UiButton>
      </div>
      <p class="ag-note">{{ t('mcp.ask.publishBy', { time: relativeTime(text.expires_at) }) }}</p>
    </template>
  </AuthShell>
</template>

<style scoped>
.ag :deep(.entry-title) { overflow-wrap: anywhere; }
.ag-icon { align-self: center; margin-bottom: 12px; color: var(--text-2); }
.ag-icon.ok { color: var(--green); }
.ag-more { margin-top: 8px; }

.ag-duration { display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px; min-width: 0; margin: 0 0 20px; padding: 0; border: 0; }
.ag-duration legend { margin-bottom: 8px; padding: 0; color: var(--text); font-size: var(--fs-md); font-weight: 500; }
.ag-duration label { position: relative; display: grid; place-items: center; height: 40px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); color: var(--text-2); font-size: var(--fs-md); font-weight: 500; white-space: nowrap; cursor: pointer; transition: background var(--dur-fast) var(--ease), color var(--dur-fast) var(--ease); }
.ag-duration label:hover { background: var(--bg-hover); color: var(--text); }
.ag-duration label.on { border-color: var(--accent); background: var(--accent-soft); color: var(--text); }
.ag-duration label:focus-within { border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
.ag-duration input { position: absolute; inset: 0; margin: 0; opacity: 0; cursor: pointer; }

.ag-lead { margin: 0 0 8px; color: var(--text); font-size: var(--fs-md); font-weight: 500; }
.ag-list { display: flex; flex-direction: column; gap: 6px; margin: 0; padding: 0; list-style: none; }
.ag-list li, .ag-never { display: flex; align-items: flex-start; gap: 8px; color: var(--text); font-size: var(--fs-md); line-height: 1.5; }
.ag-list svg, .ag-never svg { flex: none; margin-top: 2px; }
.ag-list .yes { color: var(--green); }
.ag-never { margin: 6px 0 0; }
.ag-never svg { color: var(--red); }

.ag-actions { display: flex; flex-direction: column; gap: 8px; margin-top: 24px; }
.ag-note { margin: 14px 0 0; text-align: center; color: var(--text-2); font-size: var(--fs-sm); line-height: 1.5; }

.ag-public { display: flex; align-items: flex-start; gap: 10px; margin: 0 0 16px; padding: 12px 14px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); color: var(--text); font-size: var(--fs-md); line-height: 1.5; }
.ag-public.warn { border-color: color-mix(in srgb, var(--orange) 60%, var(--border)); background: color-mix(in srgb, var(--orange) 10%, transparent); }
.ag-public svg { flex: none; margin-top: 1px; }
.ag-public a { white-space: nowrap; text-decoration: underline; text-underline-offset: 2px; }
.ag-see { white-space: nowrap; color: var(--accent-text); text-decoration: underline; text-underline-offset: 2px; }
.ag-view { align-self: flex-start; margin-bottom: 8px; }
.ag-text { max-height: min(52dvh, 560px); overflow: auto; padding: 14px 16px; border: 1px solid var(--border); border-radius: var(--r-sm); background: var(--bg); }
.ag-before { max-height: 30dvh; margin-bottom: 16px; }
.ag-before pre { text-decoration: line-through; text-decoration-color: var(--red); }
.ag-text:focus-visible { outline: none; border-color: var(--border-focus); }
.ag-text pre { margin: 0; font-family: var(--font-mono); font-size: var(--fs-sm); line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; }
/* L'aperçu ne cache pas où mène un lien. */
.ag-text :deep(.ProseMirror a[href])::after { content: ' (' attr(href) ')'; color: var(--text-2); font-size: .85em; overflow-wrap: anywhere; }

@media (min-width: 641px) { .ag-actions.row { flex-direction: row-reverse; } }
@media (max-width: 640px) {
  .ag-duration { grid-template-columns: repeat(2, 1fr); }
  .ag-duration label { height: 44px; }
  .ag-actions :deep(.btn) { height: 44px; }
}
</style>
