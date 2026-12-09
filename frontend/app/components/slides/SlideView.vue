<script setup lang="ts">
import type * as Y from 'yjs'
import { arrowGeometry, fragmentHtml, slideColor } from '~/slides/render'
import { connectorShape } from '~/slides/connectors'
import { isShapeKind, shapePath } from '~/slides/shapes'
import { slideMathRenderer } from '~/slides/mathText'
import { fontFamilyOf, fontsUsed } from '~/slides/fonts'
import { loadSlideFonts } from '~/slides/fontLoader'
import SlideIcon from './SlideIcon.vue'
import SlideCode from './SlideCode.vue'
import SlideMath from './SlideMath.vue'
import SlideEmbed from './SlideEmbed.vue'
import SlideChart from './SlideChart.vue'
import { metaOf, readSource, readTable, textOf, type Slide, type SlideElement } from '~/slides/model'
import { readTheme, themeOf, themeRadius, themeVars } from '~/slides/theme'
import { loadThemeFonts } from '~/utils/themeFonts'
import { withShare } from '~/utils/uploadContext'
import { imageStyles } from '~/slides/imageEdit'

/**
 * Une diapositive rendue en DOM et SVG (ADR 0023) : une boîte de taille logique (1920 x 1080) mise
 * à l'échelle de son conteneur. Sert au canevas, aux miniatures et plus tard au mode présentation.
 * Le slot par défaut est dessiné dans le repère logique (sélection, guides) ; `editor` remplace le
 * texte d'un élément en cours d'édition.
 */
const props = defineProps<{ doc: Y.Doc; slide: Slide; size: { w: number; h: number }; tick: number; editingId?: string | null; liveIds?: readonly string[]; mode?: 'inert' | 'edit' | 'present' }>()
/** Jeton du lien public quand la présentation est lue sans compte : ses images en ont besoin (ADR 0022). */
const shareToken = inject<string | null>('uploadShare', null)
const imgSrc = (src: string) => withShare(src, shareToken)
const root = ref<HTMLElement | null>(null)
const scale = ref(1)
let ro: ResizeObserver | null = null
onMounted(() => {
  const measure = () => { if (root.value && props.size.w) scale.value = root.value.clientWidth / props.size.w }
  measure()
  ro = new ResizeObserver(measure)
  if (root.value) ro.observe(root.value)
})
onBeforeUnmount(() => ro?.disconnect())

// Thème de présentation (#526) : le même pour tout le monde, il ne suit pas le thème de l'application.
const themeTick = ref(0)
const bumpTheme = () => { themeTick.value++ }
metaOf(props.doc).observe(bumpTheme)
onBeforeUnmount(() => metaOf(props.doc).unobserve(bumpTheme))
const theme = computed(() => { void themeTick.value; return readTheme(props.doc) })
const themeStyle = computed(() => themeVars(theme.value.id, theme.value.mode))
watchEffect(() => loadThemeFonts(themeOf(theme.value.id).fonts as Parameters<typeof loadThemeFonts>[0]))
// Charge les polices des textes affichés (hors du rendu) : au montage puis quand la liste change.
watch(() => fontsUsed(props.slide.elements).join(','), (ids) => { if (ids) void loadSlideFonts(ids.split(',')) }, { immediate: true })
defineExpose({ root, scale })

function html(el: SlideElement): string {
  void props.tick
  const f = textOf(props.doc, props.slide.id, el.id)
  return f ? fragmentHtml(f, slideMathRenderer()) : ''
}
const table = (el: SlideElement) => { void props.tick; return readTable(props.doc, props.slide.id, el.id) }
const source = (el: SlideElement) => { void props.tick; return readSource(props.doc, props.slide.id, el.id) }
const KNOWN = ['text', 'rect', 'ellipse', 'line', 'arrow', 'icon', 'image', 'table', 'code', 'math', 'embed', 'shape', 'connector', 'chart']
const num = (v: unknown, d: number) => (typeof v === 'number' && Number.isFinite(v) ? v : d)
function boxStyle(el: SlideElement) {
  return { left: `${el.x}px`, top: `${el.y}px`, width: `${el.w}px`, height: `${el.h}px`, transform: el.rotation ? `rotate(${el.rotation}deg)` : undefined, zIndex: el.z }
}
function textStyle(el: SlideElement) {
  return {
    fontSize: `${num(el.props.fontSize, 48)}px`,
    fontFamily: fontFamilyOf(el.props.font),
    color: slideColor(el.props.color, 'var(--text)'),
    textAlign: (typeof el.props.align === 'string' ? el.props.align : 'left') as 'left',
  }
}
const stroke = (el: SlideElement) => slideColor(el.props.stroke, 'none')
const fill = (el: SlideElement) => slideColor(el.props.fill, 'none')
const sw = (el: SlideElement) => num(el.props.strokeWidth, 0)
const label = (el: SlideElement) => el.alt || (el.type === 'text' ? '' : el.type)
</script>

<template>
  <div ref="root" class="sv" :style="{ aspectRatio: `${size.w} / ${size.h}`, '--ui-accent': 'var(--accent)', '--ui-bg': 'var(--bg-elevated)' }">
    <div class="sv-stage" :style="{ ...themeStyle, fontFamily: 'var(--font)', width: `${size.w}px`, height: `${size.h}px`, transform: `scale(${scale})`, background: slideColor(slide.background, 'var(--bg-elevated)') }">
      <div v-for="el in slide.elements" :key="el.id" class="sv-el" :data-el="el.id" :data-type="el.type" :style="boxStyle(el)">
        <template v-if="el.type === 'text'">
          <slot v-if="editingId === el.id || liveIds?.includes(el.id)" name="editor" :el="el" :text-style="textStyle(el)" />
          <div v-else class="sv-text slide-text" :style="textStyle(el)" :aria-label="el.alt || undefined" v-html="html(el)" />
        </template>
        <svg v-else-if="el.type === 'rect'" class="sv-svg" :viewBox="`0 0 ${el.w} ${el.h}`" role="img" :aria-label="label(el)">
          <rect :x="sw(el) / 2" :y="sw(el) / 2" :width="Math.max(0, el.w - sw(el))" :height="Math.max(0, el.h - sw(el))" :rx="num(el.props.radius, themeRadius(theme.id))" :fill="fill(el)" :stroke="stroke(el)" :stroke-width="sw(el)" />
        </svg>
        <svg v-else-if="el.type === 'ellipse'" class="sv-svg" :viewBox="`0 0 ${el.w} ${el.h}`" role="img" :aria-label="label(el)">
          <ellipse :cx="el.w / 2" :cy="el.h / 2" :rx="Math.max(0, (el.w - sw(el)) / 2)" :ry="Math.max(0, (el.h - sw(el)) / 2)" :fill="fill(el)" :stroke="stroke(el)" :stroke-width="sw(el)" />
        </svg>
        <svg v-else-if="el.type === 'line'" class="sv-svg" :viewBox="`0 0 ${el.w} ${el.h}`" role="img" :aria-label="label(el)">
          <line :x1="0" :y1="el.h / 2" :x2="el.w" :y2="el.h / 2" :stroke="slideColor(el.props.stroke, 'var(--text)')" :stroke-width="num(el.props.strokeWidth, 6)" stroke-linecap="round" />
        </svg>
        <svg v-else-if="el.type === 'arrow'" class="sv-svg" :viewBox="`0 0 ${el.w} ${el.h}`" role="img" :aria-label="label(el)">
          <template v-for="g in [arrowGeometry(el.w, el.h, num(el.props.strokeWidth, 8), el.props.head)]" :key="'a'">
            <line :x1="g.x1" :y1="g.y" :x2="g.x2" :y2="g.y" :stroke="slideColor(el.props.stroke, 'var(--text)')" :stroke-width="num(el.props.strokeWidth, 8)" stroke-linecap="butt" />
            <polygon v-if="g.endHead" :points="g.endHead" :fill="slideColor(el.props.stroke, 'var(--text)')" />
            <polygon v-if="g.startHead" :points="g.startHead" :fill="slideColor(el.props.stroke, 'var(--text)')" />
          </template>
        </svg>
        <svg v-else-if="el.type === 'shape' && isShapeKind(el.props.kind)" class="sv-svg" :viewBox="`0 0 ${el.w} ${el.h}`" role="img" :aria-label="label(el)">
          <path :d="shapePath(el.props.kind, el.w, el.h)" :fill="slideColor(el.props.fill, 'none')" :stroke="stroke(el)" :stroke-width="sw(el)" stroke-linejoin="round" />
        </svg>
        <svg v-else-if="el.type === 'connector'" class="sv-svg" :viewBox="`0 0 ${el.w} ${el.h}`" role="img" :aria-label="label(el)">
          <template v-for="g in [connectorShape(el.props, el.x, el.y)]" :key="'c'">
            <path class="sv-hit" :d="g.d" fill="none" stroke="transparent" :stroke-width="Math.max(24, num(el.props.strokeWidth, 6))" />
            <path :d="g.d" fill="none" :stroke="slideColor(el.props.stroke, 'var(--text)')" :stroke-width="num(el.props.strokeWidth, 6)" stroke-linejoin="round" stroke-linecap="butt" />
            <polygon v-for="(h, i) in g.heads" :key="i" :points="h" :fill="slideColor(el.props.stroke, 'var(--text)')" />
          </template>
        </svg>
        <div v-else-if="el.type === 'icon'" class="sv-icon" role="img" :aria-label="label(el) || String(el.props.name ?? '')"><SlideIcon :name="typeof el.props.name === 'string' ? el.props.name : ''" :color="slideColor(el.props.color, 'var(--text)')" :stroke-width="num(el.props.strokeWidth, 2)" /></div>
        <SlideChart v-else-if="el.type === 'chart'" :el="el" />
        <!-- Retouche non destructive (#502) : recadrage, masque et filtres sont des propriétés de l'élément. -->
        <div v-else-if="el.type === 'image' && typeof el.props.src === 'string' && /^(\/|https?:)/.test(el.props.src)" class="sv-imgbox" :style="imageStyles(el.props, el.w, el.h).box">
          <img class="sv-img" :src="imgSrc(el.props.src)" :alt="el.alt" draggable="false" :style="imageStyles(el.props, el.w, el.h).img" />
        </div>
        <SlideEmbed v-else-if="el.type === 'embed'" :el="el" :mode="mode ?? 'inert'" :share-token="shareToken" />
        <template v-else-if="el.type === 'table' || el.type === 'code' || el.type === 'math'">
          <slot v-if="editingId === el.id" name="edit" :el="el" />
          <table v-else-if="el.type === 'table'" class="sv-table" :style="{ fontSize: `${num(el.props.fontSize, 32)}px`, color: slideColor(el.props.color, 'var(--text)') }" :aria-label="el.alt || undefined">
            <tbody v-if="table(el)">
              <tr v-for="(row, ri) in table(el)!.cells" :key="table(el)!.rowIds[ri]" :style="{ height: `${100 / table(el)!.rowIds.length}%` }">
                <component :is="ri === 0 && el.props.header !== false ? 'th' : 'td'" v-for="(cell, ci) in row" :key="table(el)!.colIds[ci]" :class="{ head: ri === 0 && el.props.header !== false }">{{ cell }}</component>
              </tr>
            </tbody>
          </table>
          <SlideCode v-else-if="el.type === 'code'" :source="source(el)" :language="typeof el.props.language === 'string' ? el.props.language : 'plaintext'" :font-size="num(el.props.fontSize, 28)" :aria-label="el.alt || undefined" />
          <SlideMath v-else :source="source(el)" :font-size="num(el.props.fontSize, 56)" :color="slideColor(el.props.color, 'var(--text)')" role="img" :aria-label="el.alt || source(el)" />
        </template>
        <!-- Type écrit par une version plus récente : conservé dans le document, affiché comme un cadre inerte. -->
        <div v-else-if="!KNOWN.includes(el.type) && el.type !== 'group'" class="sv-unknown" role="img" :aria-label="label(el)" />
      </div>
    </div>
    <!-- Repères d'édition : même géométrie que la scène mais hors du thème de la présentation, ils gardent les jetons de l'application. -->
    <div class="sv-overlay" :style="{ width: `${size.w}px`, height: `${size.h}px`, transform: `scale(${scale})` }"><slot /></div>
  </div>
</template>

<style scoped>
.sv { position: relative; width: 100%; overflow: hidden; container-type: normal; }
.sv-stage { position: absolute; left: 0; top: 0; transform-origin: 0 0; overflow: hidden; color: var(--text); }
.sv-overlay { position: absolute; left: 0; top: 0; transform-origin: 0 0; overflow: hidden; pointer-events: none; }
.sv-overlay :deep(button), .sv-overlay :deep([data-handle]) { pointer-events: auto; }
.sv-el { position: absolute; }
/* Le cadre d'un connecteur englobe tout son tracé : seul le trait capte le pointeur. */
.sv-el[data-type='connector'] { pointer-events: none; }
.sv-hit { pointer-events: stroke; }
.sv-text { width: 100%; height: 100%; overflow: hidden; line-height: 1.2; overflow-wrap: anywhere; }
.sv-svg { width: 100%; height: 100%; display: block; overflow: visible; }
.sv-icon { width: 100%; height: 100%; }
.sv-unknown { width: 100%; height: 100%; box-sizing: border-box; border: 2px dashed var(--border-strong); border-radius: var(--r-sm); }
.sv-table { width: 100%; height: 100%; border-collapse: collapse; table-layout: fixed; line-height: 1.25; }
.sv-table th, .sv-table td { border: 2px solid var(--border-strong); padding: 0.25em 0.5em; text-align: left; vertical-align: middle; overflow: hidden; overflow-wrap: anywhere; font-weight: 400; }
.sv-table th.head { background: var(--bg-code); font-weight: 600; }
.sv-imgbox { position: relative; width: 100%; height: 100%; }
.sv-img { width: 100%; height: 100%; object-fit: contain; display: block; user-select: none; }
.slide-text :deep(p), .slide-text :deep(h1), .slide-text :deep(h2), .slide-text :deep(h3), .slide-text :deep(h4), .slide-text :deep(ul), .slide-text :deep(ol), .slide-text :deep(blockquote), .slide-text :deep(pre) { margin: 0 0 0.35em; }
.slide-text :deep(h1), .slide-text :deep(h2), .slide-text :deep(h3), .slide-text :deep(h4) { font-family: var(--font-display); font-weight: var(--slide-heading-weight, 600); letter-spacing: var(--slide-heading-tracking, 0); text-transform: var(--slide-heading-case, none); }
.slide-text :deep(h1) { font-size: 1.6em; } .slide-text :deep(h2) { font-size: 1.35em; } .slide-text :deep(h3), .slide-text :deep(h4) { font-size: 1.15em; }
.slide-text :deep(ul), .slide-text :deep(ol) { padding-left: 1.4em; }
.slide-text :deep(blockquote) { border-left: 0.12em solid var(--border-strong); padding-left: 0.6em; color: var(--text-2); }
.slide-text :deep(code) { font-family: var(--font-mono, monospace); background: var(--bg-code); padding: 0 0.2em; border-radius: 0.15em; }
.slide-text :deep(a) { color: var(--accent-text); text-decoration: underline; }
/* Formules du texte (#554) : la couleur du texte s'applique, KaTeX reste hors de la sélection de mise en forme. */
.slide-text :deep(.sm-display) { margin: 0.2em 0 0.35em; text-align: center; overflow: hidden; }
.slide-text :deep(.sm-display .katex-display) { margin: 0; }
.slide-text :deep(.sm-src) { font-family: var(--font-mono, monospace); font-size: 0.85em; white-space: pre-wrap; }
.slide-text :deep(div.sm-src) { margin: 0.2em 0 0.35em; }
</style>
