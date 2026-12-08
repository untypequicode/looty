<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { Play, FileText, ExternalLink } from 'lucide-vue-next'
import type { SlideElement } from '~/slides/model'
import { embedLabel, embedPage, embedVideo } from '~/slides/embed'
import { withShare } from '~/utils/uploadContext'
import { useI18n } from '~/composables/useI18n'
import SlideEmbedPage from './SlideEmbedPage.vue'

/**
 * Intégration d'une diapositive (ADR 0023, #496). Trois niveaux de rendu :
 *  - `inert` (miniatures, rail, historique, exports) : un cadre statique, aucun réseau, aucune lecture ;
 *  - `edit` (canevas de l'éditeur) : idem pour une vidéo, aperçu vivant (sous réserve des droits) pour une page ;
 *  - `present` (présentation, vue présentateur, lien public) : vidéo lisible, page qui s'ouvre au clic.
 * Une vidéo hébergée ailleurs ne se charge qu'après un clic sur « Charger la vidéo » (vie privée).
 */
const props = defineProps<{ el: SlideElement; mode: 'inert' | 'edit' | 'present'; shareToken?: string | null }>()
const { t } = useI18n()

const video = computed(() => embedVideo(props.el.props))
const page = computed(() => embedPage(props.el.props))
const label = computed(() => embedLabel(props.el))
const snapshotTitle = computed(() => (typeof props.el.props.title === 'string' ? props.el.props.title.trim() : ''))
const loaded = ref(false)
const root = ref<HTMLElement | null>(null)
/** Le bouton disparaît au clic : le focus passe au lecteur, sinon le clavier ne commanderait plus la présentation. */
function load() {
  loaded.value = true
  void nextTick(() => root.value?.querySelector<HTMLElement>('video, iframe')?.focus())
}
const src = computed(() => (video.value ? withShare(video.value.src, props.shareToken) : ''))
const sub = computed(() => {
  const v = video.value
  if (!v) return t('slides.embed.page')
  if (v.type === 'file') return t('slides.embed.video')
  return `${t('slides.embed.video')} · ${v.host}`
})
</script>

<template>
  <div ref="root" class="se" :data-embed="page ? 'page' : video ? 'video' : 'invalid'" :data-mode="mode">
    <!-- Page ou projet : aperçu vivant côté éditeur et présentation, jamais pour une miniature ou un export. -->
    <SlideEmbedPage v-if="page && mode !== 'inert'" :page="page" :title="snapshotTitle" :label="label" :mode="mode" :share-token="shareToken" />
    <div v-else-if="page" class="se-card" role="img" :aria-label="label || t('slides.embed.page')">
      <span class="se-ico"><FileText :size="72" aria-hidden="true" /></span>
      <span class="se-txt"><b class="se-title">{{ snapshotTitle || t('slides.embed.page') }}</b><span class="se-sub">{{ t('slides.embed.page') }}</span></span>
    </div>

    <!-- Vidéo : lecteur natif d'un fichier envoyé à Looty, ou chargement sur clic d'une adresse extérieure. -->
    <video v-else-if="video && mode === 'present' && video.type === 'file'" class="se-media" controls playsinline preload="metadata" :src="src" :aria-label="label || undefined" />
    <template v-else-if="video && mode === 'present' && loaded">
      <video v-if="video.type === 'url'" class="se-media" controls playsinline autoplay :src="video.src" :aria-label="label || undefined" />
      <iframe
        v-else-if="video.type === 'platform'" class="se-media" :src="video.embedUrl" :title="label || video.provider" allowfullscreen
        referrerpolicy="strict-origin-when-cross-origin" sandbox="allow-scripts allow-same-origin allow-popups allow-presentation" allow="fullscreen; picture-in-picture"
      />
    </template>
    <div v-else-if="video" class="se-card" :class="{ ask: mode === 'present' }" :role="mode === 'present' ? 'group' : 'img'" :aria-label="label || t('slides.embed.video')">
      <span class="se-ico"><Play :size="72" aria-hidden="true" /></span>
      <span class="se-txt">
        <b class="se-title">{{ label || t('slides.embed.video') }}</b>
        <span class="se-sub">{{ sub }}</span>
        <template v-if="mode === 'present'">
          <span class="se-note">{{ t('slides.embed.loadsFrom', { host: video.host }) }}</span>
          <span class="se-actions">
            <button type="button" class="se-btn" data-embed-load @click.stop="load">{{ t('slides.embed.load') }}</button>
            <a class="se-link" :href="video.src" target="_blank" rel="noopener noreferrer" @click.stop><ExternalLink :size="26" aria-hidden="true" />{{ t('slides.embed.openLink') }}</a>
          </span>
        </template>
      </span>
    </div>
    <div v-else class="se-card" role="img" :aria-label="t('slides.embed.invalid')">
      <span class="se-txt"><b class="se-title">{{ t('slides.embed.invalid') }}</b></span>
    </div>
  </div>
</template>

<style scoped>
.se { width: 100%; height: 100%; }
.se-media { width: 100%; height: 100%; display: block; border: 0; background: var(--bg-code); object-fit: contain; }
.se-card { width: 100%; height: 100%; box-sizing: border-box; display: flex; align-items: center; gap: 40px; padding: 0 56px; background: var(--bg-column); border: 3px solid var(--border-strong); border-radius: var(--r-lg); color: var(--text); overflow: hidden; }
.se-ico { flex: none; width: 150px; height: 150px; display: grid; place-items: center; border-radius: 50%; background: var(--accent-soft); color: var(--accent-text); }
.se-txt { min-width: 0; display: flex; flex-direction: column; gap: 10px; }
.se-title { font-size: 48px; line-height: 1.15; font-weight: 600; overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow-wrap: anywhere; }
.se-sub { font-size: 30px; color: var(--text-2); overflow-wrap: anywhere; }
.se-note { font-size: 28px; color: var(--text-2); }
.se-actions { display: flex; align-items: center; gap: 28px; margin-top: 8px; flex-wrap: wrap; }
.se-btn { height: 72px; padding: 0 36px; border-radius: var(--r-md); background: var(--accent); color: var(--text-on-accent); font-size: 32px; font-weight: 600; cursor: pointer; }
.se-btn:hover { filter: brightness(1.08); }
.se-btn:focus-visible, .se-link:focus-visible { outline: none; box-shadow: 0 0 0 5px var(--border-focus); }
.se-link { display: inline-flex; align-items: center; gap: 10px; font-size: 30px; color: var(--accent-text); text-decoration: underline; border-radius: var(--r-sm); }
</style>
