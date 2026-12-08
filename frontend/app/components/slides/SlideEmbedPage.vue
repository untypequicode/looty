<script setup lang="ts">
import { computed } from 'vue'
import { useQuery } from '@tanstack/vue-query'
import { FileText, Presentation, PenTool, FolderCode, Lock } from 'lucide-vue-next'
import type { Page } from '~/types'
import { api } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'
import { pageExcerpt, pageKindOf, pagePath, type EmbedPage, type EmbedPageKind } from '~/slides/embed'

/**
 * Aperçu vivant d'une page ou d'un projet intégré (titre, icône du type, extrait), lu avec les droits de
 * la personne qui regarde : sans accès (ou page supprimée) elle ne voit qu'un cadre « Pas d'accès », jamais le contenu.
 * Sans compte (lien public) rien n'est demandé au serveur. En présentation, un clic ouvre la page dans un nouvel onglet.
 */
const props = defineProps<{ page: EmbedPage; title: string; label: string; mode: 'edit' | 'present'; shareToken?: string | null }>()
const { t } = useI18n()

const { data, isError, isPending } = useQuery({
  queryKey: computed(() => ['slides', 'embed-page', props.page.ws, props.page.id]),
  queryFn: () => api<Page>(`/api/workspaces/${props.page.ws}/pages/${props.page.id}`, { silent: true }),
  enabled: computed(() => !props.shareToken),
  retry: false,
  staleTime: 30_000,
})
const denied = computed(() => !!props.shareToken || isError.value)
const kind = computed<EmbedPageKind>(() => (data.value ? pageKindOf(data.value) : 'doc'))
const ICONS = { doc: FileText, slides: Presentation, canvas: PenTool, project: FolderCode }
const emoji = computed(() => (data.value?.icon && !data.value.icon.startsWith('http') ? data.value.icon : ''))
const name = computed(() => data.value?.title?.trim() || props.title || t('slides.embed.untitledPage'))
const excerpt = computed(() => (kind.value === 'doc' ? pageExcerpt(data.value?.content) : ''))
const href = computed(() => pagePath(props.page))
</script>

<template>
  <div v-if="denied" class="sp-card sp-denied" role="img" :aria-label="t('slides.embed.noAccess')" data-embed-denied>
    <span class="sp-ico"><Lock :size="72" aria-hidden="true" /></span>
    <span class="sp-txt"><b class="sp-title">{{ t('slides.embed.noAccess') }}</b><span class="sp-sub">{{ t('slides.embed.noAccessHint') }}</span></span>
  </div>
  <div v-else-if="isPending" class="sp-card" role="status" :aria-label="t('slides.embed.loading')">
    <span class="sp-ico"><FileText :size="72" aria-hidden="true" /></span>
    <span class="sp-txt"><b class="sp-title">{{ title || t('slides.embed.page') }}</b><span class="sp-sub">{{ t('slides.embed.loading') }}</span></span>
  </div>
  <component
    :is="mode === 'present' ? 'a' : 'div'" v-else class="sp-card sp-live" data-embed-page :data-page-id="page.id"
    :href="mode === 'present' ? href : undefined" :target="mode === 'present' ? '_blank' : undefined" :rel="mode === 'present' ? 'noopener' : undefined"
    :aria-label="mode === 'present' ? t('slides.embed.openPage', { title: name }) : undefined" :role="mode === 'present' ? undefined : 'group'"
  >
    <span class="sp-ico"><span v-if="emoji" class="sp-emoji" aria-hidden="true">{{ emoji }}</span><component :is="ICONS[kind]" v-else :size="72" aria-hidden="true" /></span>
    <span class="sp-txt">
      <b class="sp-title">{{ name }}</b>
      <span class="sp-sub">{{ t(`slides.embed.kind.${kind}`) }}</span>
      <span v-if="excerpt" class="sp-excerpt">{{ excerpt }}</span>
      <span v-if="mode === 'present'" class="sp-open">{{ t('slides.embed.open') }}</span>
    </span>
  </component>
</template>

<style scoped>
.sp-card { width: 100%; height: 100%; box-sizing: border-box; display: flex; align-items: center; gap: 40px; padding: 0 56px; background: var(--bg-column); border: 3px solid var(--border-strong); border-radius: var(--r-lg); color: var(--text); overflow: hidden; text-decoration: none; }
a.sp-card { cursor: pointer; }
a.sp-card:hover { border-color: var(--accent); }
a.sp-card:focus-visible { outline: none; box-shadow: 0 0 0 5px var(--border-focus); }
.sp-ico { flex: none; width: 150px; height: 150px; display: grid; place-items: center; border-radius: 50%; background: var(--accent-soft); color: var(--accent-text); }
.sp-denied .sp-ico { background: var(--bg-hover); color: var(--text-2); }
.sp-emoji { font-size: 80px; line-height: 1; }
.sp-txt { min-width: 0; display: flex; flex-direction: column; gap: 10px; }
.sp-title { font-size: 48px; line-height: 1.15; font-weight: 600; overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow-wrap: anywhere; }
.sp-sub { font-size: 30px; color: var(--text-2); }
.sp-excerpt { font-size: 28px; line-height: 1.3; color: var(--text-2); overflow: hidden; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow-wrap: anywhere; }
.sp-open { font-size: 28px; color: var(--accent-text); text-decoration: underline; }
</style>
