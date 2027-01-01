<script setup lang="ts">
import { CloudOff, Download, ExternalLink, FileArchive } from 'lucide-vue-next'
import type { PortalItem } from '~/composables/usePortalSite'
import { isEmptyPage, type ReaderProject } from '~/composables/useProjectReader'
import { IMAGE_EXT } from '~/editor/notebookMarkdown'
import { fileSize, isPdfKind } from '~/composables/useProjects'
import { useI18n } from '~/composables/useI18n'

/** Contenu d'un document du portail, selon son type : texte, canevas, projet, présentation ou fichier. */
const props = defineProps<{ item: PortalItem; base: string; offline?: boolean }>()
const { t } = useI18n()
const enc = (p: string) => p.split('/').map(encodeURIComponent).join('/')

/** Projet lu dans la version publiée : son PDF, ou ses notebooks et leurs images. */
const project = computed<ReaderProject | null>(() => {
  const p = props.item.project
  if (!p || p.kind === 'site') return null
  const f = props.item.files
  return {
    kind: p.kind,
    main: p.main,
    notebooks: p.notebooks,
    pdf: isPdfKind(p.kind) && p.has_pdf ? `${f}output.pdf` : null,
    notebook: async (path) => {
      const r = await fetch(`${f}nb/${enc(path)}`, { credentials: 'same-origin' })
      if (!r.ok) throw new Error(String(r.status))
      return r.text()
    },
    // Le fichier du notebook fait partie de ses sources : proposé avec elles seulement.
    download: p.sources ? (path) => `${f}nb/${enc(path)}?download=1` : null,
    pdfDownload: `${f}output.pdf?download=1`,
    files: p.images ?? null,
    fileUrl: ([first, alt]) => { const hit = [first, alt].find((x) => x && IMAGE_EXT.test(x)); return hit ? `${f}img/${enc(hit)}` : null },
  }
})
const runFiles = computed(() => props.item.project?.run?.map((x) => ({ path: x.path, size: x.size, hash: x.hash, url: `${props.item.files}${enc(x.name)}` })) ?? null)
const hasText = computed(() => !isEmptyPage(props.item.html))
const mime = computed(() => props.item.mime ?? '')
const file = computed(() => `${props.item.files}file`)
const preview = computed<'pdf' | 'image' | 'video' | 'audio' | null>(() => (mime.value === 'application/pdf' ? 'pdf' : mime.value.startsWith('image/') ? 'image' : mime.value.startsWith('video/') ? 'video' : mime.value.startsWith('audio/') ? 'audio' : null))
</script>

<template>
  <div class="pc">
    <img v-if="item.canvas" class="pc-canvas" :src="`${item.files}canvas.svg`" :alt="item.title" />
    <DocViewer v-if="hasText" :key="item.key" :html="item.html" class="pc-prose" />
    <template v-if="project">
      <PortalRunNotebook v-if="runFiles && !offline" :key="`r-${item.key}`" :project="project" :files="runFiles" class="pc-project" />
      <DocProjectView v-else :key="`p-${item.key}`" :project="project" :name="item.title" class="pc-project" />
    </template>
    <template v-if="item.type === 'site'">
      <p v-if="offline" class="pc-off"><CloudOff :size="16" aria-hidden="true" /> {{ t('portal.site.siteOffline') }}</p>
      <iframe v-else-if="item.site" :key="item.site" class="pc-site" :class="{ after: hasText }" :src="item.site" :title="item.title" sandbox="allow-scripts allow-forms allow-popups allow-modals allow-downloads allow-popups-to-escape-sandbox" referrerpolicy="no-referrer" data-testid="portal-site" />
      <a v-if="item.site && !offline" class="pc-full" :href="item.site" target="_blank" rel="noopener"><ExternalLink :size="15" aria-hidden="true" /> {{ t('portal.site.fullPage') }}</a>
    </template>
    <template v-if="item.project">
      <a v-if="item.project?.sources" class="pc-dl" :href="`${item.files}sources.zip?download=1`" download><FileArchive :size="17" aria-hidden="true" /><span>{{ t('portal.site.sources') }}<small>{{ t('portal.site.sourcesHint') }}</small></span><Download :size="16" aria-hidden="true" /></a>
    </template>
    <template v-if="item.type === 'slides'">
      <SlidesPublicSlides :key="`s-${item.key}`" :token="`portal:${item.files}`" :title="item.title" :state="item.state ?? null" embedded />
    </template>
    <PortalSiteStudy v-if="item.type === 'study'" :key="`t-${item.key}`" :item="item" :base="base" />
    <template v-if="item.type === 'file'">
      <ViewerPdf v-if="preview === 'pdf'" :src="file" :name="item.name" height="78vh" :download="`${file}?download=1`" />
      <img v-else-if="preview === 'image'" class="pc-canvas" :src="file" :alt="item.title" />
      <video v-else-if="preview === 'video'" class="pc-media" controls playsinline preload="metadata" :src="file" />
      <audio v-else-if="preview === 'audio'" class="pc-media" controls preload="metadata" :src="file" />
      <a v-if="preview !== 'pdf'" class="pc-dl" :href="`${file}?download=1`" download><Download :size="17" aria-hidden="true" /><span>{{ item.name }}<small>{{ t('portal.site.download', { size: fileSize(item.size ?? 0) }) }}</small></span></a>
    </template>
  </div>
</template>

<style scoped>
.pc { min-width: 0; }
.pc-prose { font-size: 17px; line-height: 1.7; }
.pc-prose :deep(.ProseMirror) { font-size: inherit; line-height: inherit; }
.pc-prose :deep(.ProseMirror > p) { margin: .7em 0; }
.pc-prose :deep(.ProseMirror p) { text-wrap: pretty; }
.pc-prose :deep(.ProseMirror > :first-child) { margin-top: 0; }
.pc-prose :deep(:is(h1, h2, h3, h4)) { scroll-margin-top: 24px; text-wrap: balance; }
/* Rien ne dépasse de la colonne : un tableau ou une formule trop larges défilent dans leur propre cadre. */
.pc-prose :deep(.tableWrapper), .pc-prose :deep(.katex-display) { max-width: 100%; overflow-x: auto; overflow-y: hidden; }
/* La poignée de hauteur d'un graphe ne sert qu'à l'écriture. */
.pc-prose :deep(.gr-host) { resize: none; }
.pc-prose + .pc-project { margin-top: 36px; }
.pc-canvas { display: block; width: 100%; height: auto; max-height: 80vh; margin: 0 0 28px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); object-fit: contain; }
.pc-media { display: block; width: 100%; margin: 0 0 20px; border-radius: var(--r-md); }
video.pc-media { max-height: 78vh; background: var(--bg-code); }
/* Fond du navigateur, clair : un site qui n'en donne pas est écrit pour cela, quel que soit le thème du portail. */
.pc-site { display: block; width: 100%; height: 78vh; min-height: 420px; border: 1px solid var(--border); border-radius: var(--r-md); color-scheme: light; background: Canvas; }
.pc-site.after { margin-top: 36px; }
.pc-full { display: inline-flex; align-items: center; gap: 8px; min-height: 44px; color: var(--accent-text); font-size: var(--fs-md); font-weight: 500; }
.pc-full:focus-visible { outline: none; border-radius: var(--r-sm); box-shadow: 0 0 0 2px var(--border-focus); }
.pc-off { display: flex; align-items: center; gap: 10px; margin: 0; padding: 14px 16px; border-radius: var(--r-md); background: var(--bg-hover); color: var(--text); }
.pc-off svg { flex: none; }
.pc-dl { display: flex; align-items: center; gap: 14px; margin-top: 20px; padding: 14px 16px; border: 1px solid var(--border-strong); border-radius: var(--r-md); background: var(--bg-card); color: var(--text); text-decoration: none; }
.pc-dl:hover { background: var(--bg-card-hover); }
.pc-dl:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.pc-dl > svg { flex: none; color: var(--text-2); }
.pc-dl span { flex: 1; min-width: 0; font-size: var(--fs-lg); font-weight: 600; overflow-wrap: anywhere; }
.pc-dl small { display: block; color: var(--text-2); font-size: var(--fs-sm); font-weight: 400; }
@media (max-width: 639px) {
  .pc-prose { font-size: 16px; line-height: 1.65; }
  /* Colonnes lisibles plutôt que mots coupés : le tableau défile dans son cadre. */
  .pc-prose :deep(table) { table-layout: auto; width: max-content; min-width: 100%; }
  .pc-prose :deep(:is(th, td)) { min-width: 92px; max-width: 240px; overflow-wrap: normal; }
}
</style>
