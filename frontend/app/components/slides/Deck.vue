<script setup lang="ts">
import * as Y from 'yjs'
import { HocuspocusProvider } from '@hocuspocus/provider'
import type { Editor as TEditor } from '@tiptap/vue-3'
import {
  Circle, ChartColumn, Code, ChevronDown, Hexagon, Spline, Clapperboard, ChevronRight, ChevronUp, Copy, FolderPlus, Grid3x3, Image as ImageIcon, MessageSquare, MessageSquarePlus, Minus, MoveRight, Pencil, Plus, Redo2, Shapes, Sigma, Square, Table as TableIcon, Trash2, Type, Undo2, X, ZoomIn, ZoomOut,
} from 'lucide-vue-next'
import { useDebounceFn, useLocalStorage } from '@vueuse/core'
import { socketBase } from '~/composables/useRealtime'
import { uploadFile } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'
import { useCollabRecovery } from '~/composables/useCollabRecovery'
import { useComments } from '~/composables/useComments'
import { useWorkspace } from '~/composables/useWorkspace'
import { promptDialog } from '~/composables/useConfirm'
import { toast } from '~/composables/useToast'
import { HANDLES, angleFromCenter, boundsOf, marquee, normalizeAngle, resizeBox, rotatedBounds, snap, type Box, type Guide, type Handle, type Rect } from '~/slides/geometry'
import {
  SLIDES_SCHEMA, addConnector, addElement, addFreeConnector, addTableColumn, addTableRow, alignElements, createSlide, createUndo, deleteElements, deleteSlide, distributeElements, duplicateElements, duplicateSlide, expandGroups, groupElements, initDoc, MAX_TEXT,
  groupSlides, isNewerThanClient, listSlides, metaOf, moveSlide, moveZ, readTable, removeTableColumn, removeTableRow, restoreFrom, setSection, slideSize, slidesOf, setSlideBackground, textOf, ungroupElements, updateElement, updateElements, type ElementPatch, type SlideElement, type ZMove,
} from '~/slides/model'
import { CLIP_MIME, clipImageSources, copyElements, copySlides, decodeClip, encodeClip, pasteElements, pasteSlides, remapImages, type ClipPayload } from '~/slides/clipboard'
import { shouldReloadOnce } from '~/slides/reloadGuard'
import { keyAction, nextElementId, nudgeOf } from '~/slides/keyboard'
import { SIDES, nearestSide, sidePoint, type Side } from '~/slides/connectors'
import { SHAPE_SIZE, type ShapeKind } from '~/slides/shapes'
import { anchorCounts, anchorTarget, elementAnchor, parseAnchor, slideAnchor } from '~/slides/comments'
import { GRID, midpoint, distance, pinchZoom, snapMove, snapRect, stepZoom, wheelZoom, clampZoom } from '~/slides/view'
import type { AlignMode } from '~/slides/geometry'
import { usePreviewSync } from '~/slides/previewSync'
import SlideView from './SlideView.vue'
import PresentLauncher from './PresentLauncher.vue'
import PresentPanel from './PresentPanel.vue'
import TextEdit from './TextEdit.vue'
import ElementEdit from './ElementEdit.vue'
import { readTheme, setTheme, themeVars, type ThemeChoice } from '~/slides/theme'
import Inspector from './Inspector.vue'
import A11yPanel from './A11yPanel.vue'
import LazyThumb from './LazyThumb.vue'
import SlidesHistory from './History.vue'
import IconPicker from './IconPicker.vue'
import EmbedDialog from './EmbedDialog.vue'
import ChartDialog from './ChartDialog.vue'
import ImageCrop from './ImageCrop.vue'
import ImageReplaceDialog from './ImageReplaceDialog.vue'
import { cropProps, fitBoxToImage, readCrop, type Insets } from '~/slides/imageEdit'
import ShapePicker from './ShapePicker.vue'

/**
 * Présentation d'une page (ADR 0023) : rail de miniatures, canevas et panneau de propriétés, édités
 * à plusieurs dans le document Yjs « slides:<page> ». Annulation par personne, présence (sélection et
 * curseur des autres personnes), lecture seule sans droit d'écriture.
 */
const props = defineProps<{ pageId: string; canEdit: boolean; canComment?: boolean; user: { name: string; color: string } }>()
const emit = defineEmits<{
  (e: 'status', s: 'connecting' | 'synced' | 'offline' | 'denied'): void
  (e: 'collaborators', users: { name: string; color: string }[]): void
  /** Plan des diapositives (identifiants, noms d'éléments) : libellés des commentaires ancrés, côté page. */
  (e: 'outline', outline: { id: string; elements: { id: string; label: string }[] }[]): void
}>()
/** Historique des versions (ouvert depuis le menu de la page). */
const historyOpen = defineModel<boolean>('historyOpen', { default: false })
const { t } = useI18n()
const config = useRuntimeConfig()

const ydoc = new Y.Doc()
const collabUrl = (config.public.collabUrl as string) || `${socketBase()}/collab`
const provider = new HocuspocusProvider({ url: `${collabUrl}${collabUrl.includes('?') ? '&' : '?'}schema=${SLIDES_SCHEMA}`, name: `slides:${props.pageId}`, document: ydoc })
const undo = createUndo(ydoc)
const synced = ref(false)
const newer = ref(false)
const reloadPage = () => location.reload()
const canWrite = computed(() => props.canEdit && synced.value && !newer.value)

// --- État du document, relu (au plus une fois par image) à chaque changement ---
const tick = ref(0)
let raf = 0
const bump = () => { if (!raf) raf = requestAnimationFrame(() => { raf = 0; tick.value++ }) }
slidesOf(ydoc).observeDeep(bump)
metaOf(ydoc).observe(bump)
const slides = computed(() => { void tick.value; return listSlides(ydoc) })
const size = computed(() => { void tick.value; return slideSize(ydoc) })
// Thème de présentation (#526) : choix de l'auteur, partagé par tous ; la palette des sélecteurs de couleur en est tirée.
const deckTheme = computed(() => { void tick.value; return readTheme(ydoc) })
provide('slidesPalette', computed(() => Object.fromEntries(Object.entries(themeVars(deckTheme.value.id, deckTheme.value.mode)).filter(([k]) => k.startsWith('--pal-')))))
const onTheme = (p: Partial<ThemeChoice>) => { if (canWrite.value) setTheme(ydoc, p) }
const cur = ref<string>('')
const sel = ref<string[]>([])
const editingId = ref<string | null>(null)
const textEditor = shallowRef<TEditor | null>(null)
const curSlide = computed(() => slides.value.find((s) => s.id === cur.value) ?? slides.value[0] ?? null)
const selected = computed(() => (curSlide.value ? curSlide.value.elements.filter((e) => sel.value.includes(e.id)) : []))

// --- Annonces pour les lecteurs d'écran (région aria-live) ---
const live = ref('')
/** Vrai pendant le tour où une action vient d'être annoncée : la sélection qu'elle change ne recouvre pas son annonce. */
let actionTick = false
const sayNow = (msg: string) => { live.value = ''; void nextTick(() => { live.value = msg }) }
const sayDebounced = useDebounceFn(sayNow, 150)
/**
 * Annonce aux lecteurs d'écran. Une action (copier, déplacer…) marque le tour en cours : la sélection qu'elle change
 * dans ce même tour ne recouvre pas son annonce. Une touche suivante, même très rapide, s'annonce toujours.
 */
function say(msg: string, selection = false) {
  if (!selection) { actionTick = true; void nextTick(() => { actionTick = false }) }
  void sayDebounced(msg)
}
const typeLabel = (e: SlideElement) => t(`slides.types.${e.type}`)
/** « Image : texte alternatif » ; une image sans texte alternatif le dit. */
const describe = (e: SlideElement) => (e.alt ? t('slides.kb.typeAlt', { type: typeLabel(e), alt: e.alt }) : e.type === 'image' ? t('slides.kb.noAlt', { type: typeLabel(e) }) : typeLabel(e))
/** Élément qui a le focus clavier (bouton invisible de la liste) : encadré, même en lecture seule. */
const kbFocus = ref<string | null>(null)
const kbFocusEl = computed(() => curSlide.value?.elements.find((e) => e.id === kbFocus.value) ?? null)
function onKbFocus(id: string) {
  kbFocus.value = id
  if (!editingId.value && curSlide.value) sel.value = expandGroups(curSlide.value.elements, [id])
}
function onKbClick(id: string) {
  if (editingId.value || !curSlide.value) return
  sel.value = expandGroups(curSlide.value.elements, sel.value.includes(id) ? sel.value.filter((i) => i !== id) : [...sel.value, id])
}
watch(sel, (ids, prev) => {
  if (editingId.value || actionTick) return
  const els = curSlide.value?.elements ?? []
  if (!ids.length) { if (prev.length) say(t('slides.kb.none'), true); return }
  if (ids.length > 1) { say(t('slides.kb.multi', { count: ids.length }), true); return }
  const i = els.findIndex((x) => x.id === ids[0])
  if (i >= 0) say(t('slides.kb.selected', { label: describe(els[i]!), n: i + 1, total: els.length }), true)
})
watch(editingId, (id) => {
  const e = id ? curSlide.value?.elements.find((x) => x.id === id) : null
  if (e) say(t('slides.kb.editing', { label: describe(e) }))
})
const canUndo = ref(false)
const canRedo = ref(false)
const syncUndo = () => { canUndo.value = undo.undoStack.length > 0; canRedo.value = undo.redoStack.length > 0 }
undo.on('stack-item-added', syncUndo)
undo.on('stack-item-popped', syncUndo)
undo.on('stack-cleared', syncUndo)

watch(slides, (list) => {
  if (!list.length) return
  if (!list.some((s) => s.id === cur.value)) { cur.value = list[0]!.id; sel.value = [] }
  const ids = new Set(curSlide.value?.elements.map((e) => e.id))
  const keep = sel.value.filter((i) => ids.has(i))
  if (keep.length !== sel.value.length) sel.value = keep
  if (editingId.value && !ids.has(editingId.value)) editingId.value = null
}, { immediate: true })
watch(cur, () => { sel.value = []; editingId.value = null; cropId.value = null })

// --- Retouche d'image (#502) : recadrage sur le canevas, remplacement par choix ou envoi ---
const cropId = ref<string | null>(null)
const replaceOpen = ref(false)
const cropEl = computed(() => (cropId.value ? curSlide.value?.elements.find((e) => e.id === cropId.value && e.type === 'image') ?? null : null))
watch([sel, cropEl], () => { if (cropId.value && (sel.value.length !== 1 || sel.value[0] !== cropId.value || !cropEl.value)) cropId.value = null })
async function startCrop() {
  const el = single.value
  if (!canWrite.value || !el || el.type !== 'image' || el.locked) return
  editingId.value = null
  undo.stopCapturing()
  // Le format de la boîte doit être celui de l'image, sinon le premier recadrage la déformerait.
  if (typeof el.props.src === 'string') {
    const fit = fitBoxToImage({ x: el.x, y: el.y, w: el.w, h: el.h, rotation: el.rotation }, readCrop(el.props), await imageSize(el.props.src))
    if (fit && canWrite.value && single.value?.id === el.id) updateElements(ydoc, slideId(), new Map([[el.id, { x: fit.x, y: fit.y, w: fit.w, h: fit.h }]]))
  }
  if (single.value?.id === el.id) cropId.value = el.id
}
function endCrop() {
  undo.stopCapturing()
  cropId.value = null
  void nextTick(() => frameEl.value?.focus({ preventScroll: true }))
}
function onCrop(v: { crop: Insets; box: Box }) {
  if (!canWrite.value || !cropId.value) return
  // Pas de stopCapturing ici : tout le recadrage (glissement ou touches répétées) forme une seule étape d'annulation.
  updateElements(ydoc, slideId(), new Map([[cropId.value, { x: v.box.x, y: v.box.y, w: v.box.w, h: v.box.h, props: cropProps(v.crop) }]]))
}
/** Images déjà jointes à cette présentation : les fichiers de la page. */
const imageChoices = computed(() => {
  void tick.value
  const seen = new Map<string, string>()
  for (const s of slides.value) for (const e of s.elements) if (e.type === 'image' && typeof e.props.src === 'string' && e.props.src && !seen.has(e.props.src)) seen.set(e.props.src, e.alt || e.props.src.split('/').pop() || '')
  return [...seen].map(([src, name]) => ({ src, name }))
})
/** Nouvelle source : recadrage remis à zéro, boîte ajustée au format de l'image dans l'ancienne, masque et filtres gardés. */
async function replaceWith(src: string, name: string) {
  const el = single.value
  if (!canWrite.value || !el || el.type !== 'image') return
  const dims = await imageSize(src)
  const k = Math.min(el.w / dims.w, el.h / dims.h)
  const w = Math.max(8, Math.round(dims.w * k))
  const h = Math.max(8, Math.round(dims.h * k))
  const oldName = typeof el.props.src === 'string' ? (el.props.src.split('/').pop() ?? '') : ''
  patchSel({ x: Math.round(el.x + (el.w - w) / 2), y: Math.round(el.y + (el.h - h) / 2), w, h, ...(!el.alt || el.alt === oldName ? { alt: name } : {}), props: { src, cropT: undefined, cropR: undefined, cropB: undefined, cropL: undefined } })
  undo.stopCapturing()
}
async function replaceUpload(file: File) {
  const r = await uploadFile(file)
  await replaceWith(r.url, r.name)
}
const imageSize = (src: string) => new Promise<{ w: number; h: number }>((res) => {
  const img = new window.Image()
  img.onload = () => res({ w: img.naturalWidth || 640, h: img.naturalHeight || 360 })
  img.onerror = () => res({ w: 640, h: 360 })
  img.src = src
})

/** Présentation neuve : sa première diapositive est créée par la première personne qui peut modifier. */
function ensureInit() {
  if (synced.value && props.canEdit && !newer.value && slidesOf(ydoc).size === 0) initDoc(ydoc)
}
watch(() => props.canEdit, ensureInit)
provider.on('synced', () => {
  synced.value = true
  emit('status', 'synced')
  if (isNewerThanClient(ydoc)) { newer.value = true; return }
  ensureInit()
  undo.clear()
  syncUndo()
})
const recovery = useCollabRecovery(provider, { onLost: () => emit('status', 'offline') })
provider.on('authenticationFailed', ({ reason }: { reason?: string }) => {
  if (recovery.classify(reason) === 'transient') { emit('status', 'offline'); return }
  // Interface plus ancienne que le serveur : un rechargement suffit (une fois), sinon on l'indique sans parler d'accès refusé.
  if (reason === 'outdated-client') {
    if (!synced.value && shouldReloadOnce(typeof sessionStorage === 'undefined' ? null : sessionStorage, props.pageId)) { location.reload(); return }
    newer.value = true
    return
  }
  emit('status', 'denied')
})
provider.on('status', ({ status }: { status: string }) => { if (status === 'disconnected') emit('status', 'offline') })
onMounted(() => emit('status', 'connecting'))

// --- Présence ---
interface Peer { id: number; name: string; color: string; slide: string; sel: string[]; x?: number; y?: number; editing?: string }
const peers = ref<Peer[]>([])
provider.setAwarenessField('user', props.user)
provider.on('awarenessUpdate', () => {
  const mine = provider.awareness?.clientID
  const list: Peer[] = []
  provider.awareness?.getStates().forEach((s: any, id: number) => {
    if (id === mine || !s.user) return
    const p = s.slides ?? {}
    list.push({ id, name: s.user.name, color: s.user.color, slide: p.slide ?? '', sel: Array.isArray(p.sel) ? p.sel : [], x: p.x, y: p.y, editing: typeof p.editing === 'string' ? p.editing : undefined })
  })
  peers.value = list
  const seen = new Set<string>()
  emit('collaborators', list.filter((p) => !seen.has(p.name) && seen.add(p.name)).map((p) => ({ name: p.name, color: p.color })))
})
let pointer: { x: number; y: number } | null = null
watch([cur, sel, editingId], () => { announceAt = 0; announce() }, { deep: true })
let announceAt = 0
function announce() {
  const now = Date.now()
  if (now - announceAt < 30 && pointer) return
  announceAt = now
  provider.setAwarenessField('slides', { slide: cur.value, sel: sel.value, editing: editingId.value ?? undefined, x: pointer?.x, y: pointer?.y })
}
const peersOn = (id: string) => peers.value.filter((p) => p.slide === id)
const peersHere = computed(() => (curSlide.value ? peersOn(curSlide.value.id) : []))
/** Cadres de sélection des autres personnes sur la diapositive affichée. */
const peerBoxes = computed(() => {
  const out: { key: string; name: string; color: string; editing: boolean; style: Record<string, string> }[] = []
  for (const p of peersHere.value) {
    for (const id of p.sel) {
      const e = curSlide.value?.elements.find((x) => x.id === id)
      if (e) out.push({ key: `${p.id}-${id}`, name: p.name, color: p.color, editing: p.editing === id, style: { left: `${e.x}px`, top: `${e.y}px`, width: `${e.w}px`, height: `${e.h}px`, transform: `rotate(${e.rotation}deg)`, outlineColor: p.color, outlineWidth: `${2 / Math.max(0.1, scale.value)}px` } })
    }
  }
  return out
})
const initials = (n: string) => n.trim().slice(0, 1).toUpperCase() || '?'
/** Zones de texte de la diapositive que d'autres personnes sont en train de modifier : affichées en direct, avec leur curseur. */
const liveIds = computed(() => [...new Set(peersHere.value.map((p) => p.editing).filter((id): id is string => !!id && !!curSlide.value?.elements.some((e) => e.id === id && e.type === 'text')))])
/** Identité d'un fragment de texte : change si la zone est remplacée (restauration d'une version), pour recréer l'éditeur. */
const fragKey = (f: Y.XmlFragment | null) => { const it = (f as unknown as { _item?: { id: { client: number; clock: number } } } | null)?._item; return it ? `${it.id.client}:${it.id.clock}` : 'root' }

// --- Ajustement du canevas au conteneur ---
const stageBox = ref<HTMLElement | null>(null)
const view = ref<InstanceType<typeof SlideView> | null>(null)
const box = reactive({ w: 800, h: 450 })
let ro: ResizeObserver | null = null
onMounted(() => {
  const measure = () => { if (stageBox.value) { box.w = stageBox.value.clientWidth; box.h = stageBox.value.clientHeight } }
  measure()
  ro = new ResizeObserver(measure)
  if (stageBox.value) ro.observe(stageBox.value)
})
/** Zoom : « fit » ajuste la diapositive à la zone ; sinon un nombre (1 = taille réelle). */
const zoom = ref<'fit' | number>('fit')
const fitScale = computed(() => {
  const margin = 24
  return Math.max(0.05, Math.min((box.w - margin * 2) / size.value.w, (box.h - margin * 2) / size.value.h))
})
const zoomValue = computed(() => (zoom.value === 'fit' ? fitScale.value : zoom.value))
const frameStyle = computed(() => ({ width: `${Math.floor(size.value.w * zoomValue.value)}px` }))
const setZoom = (z: number) => { zoom.value = clampZoom(z) }
const zoomBy = (dir: 1 | -1) => setZoom(stepZoom(zoomValue.value, dir))
const zoomPct = computed(() => `${Math.round(zoomValue.value * 100)}%`)
function onWheel(e: WheelEvent) {
  if (!(e.ctrlKey || e.metaKey)) return
  e.preventDefault()
  setZoom(wheelZoom(zoomValue.value, e.deltaY))
}
/** Grille magnétique (réglage personnel). */
const grid = useLocalStorage<boolean>('looty.slides.grid', false)

// Gestes tactiles : pincement pour zoomer, deux doigts pour déplacer la vue.
const touches = new Map<number, { x: number; y: number }>()
let gesture: { dist: number; zoom: number; mid: { x: number; y: number } } | null = null
const inGesture = () => gesture !== null
function onTouchDown(e: PointerEvent) {
  if (e.pointerType !== 'touch') return
  touches.set(e.pointerId, { x: e.clientX, y: e.clientY })
  if (touches.size === 2) {
    const [a, b] = [...touches.values()] as [{ x: number; y: number }, { x: number; y: number }]
    gesture = { dist: distance(a, b), zoom: zoomValue.value, mid: midpoint(a, b) }
    // Un geste à deux doigts n'est jamais un déplacement d'élément.
    drag = null
    connectPreview.value = null
    guides.value = []
    marqueeRect.value = null
  }
}
function onTouchMove(e: PointerEvent) {
  if (e.pointerType !== 'touch' || !touches.has(e.pointerId)) return
  touches.set(e.pointerId, { x: e.clientX, y: e.clientY })
  if (!gesture || touches.size < 2) return
  e.stopPropagation()
  const [a, b] = [...touches.values()] as [{ x: number; y: number }, { x: number; y: number }]
  setZoom(pinchZoom(gesture.zoom, gesture.dist, distance(a, b)))
  const m = midpoint(a, b)
  if (stageBox.value) { stageBox.value.scrollLeft -= m.x - gesture.mid.x; stageBox.value.scrollTop -= m.y - gesture.mid.y }
  gesture.mid = m
}
function onTouchUp(e: PointerEvent) {
  if (!touches.delete(e.pointerId)) return
  if (touches.size < 2) gesture = null
}
const scale = computed(() => view.value?.scale ?? zoomValue.value)
function frameRect(): DOMRect | null { return (view.value?.root as HTMLElement | null)?.getBoundingClientRect() ?? null }
function toCanvas(e: { clientX: number; clientY: number }) {
  const r = frameRect()
  if (!r) return { x: 0, y: 0 }
  const s = r.width / size.value.w
  return { x: (e.clientX - r.left) / s, y: (e.clientY - r.top) / s }
}

// --- Commentaires ancrés (panneau de la page, table des commentaires de la page) ---
const { wsId } = useWorkspace()
const { threads } = useComments(wsId, ref('page'), computed(() => props.pageId))
usePreviewSync({ wsId, pageId: props.pageId, doc: ydoc, tick, active: canWrite })
const counts = computed(() => anchorCounts(threads.value.map((th) => ({ anchor: th.root.anchor, resolved: !!th.root.resolved_at }))))
const slideComments = (id: string) => counts.value.bySlide.get(id) ?? 0
const elementBubbles = computed(() => {
  const out: { id: string; n: number; style: Record<string, string> }[] = []
  for (const e of curSlide.value?.elements ?? []) {
    const n = counts.value.byElement.get(`${curSlide.value!.id}:${e.id}`) ?? 0
    if (n) out.push({ id: e.id, n, style: { left: `${e.x + e.w}px`, top: `${e.y}px`, '--k': String(1 / Math.max(0.1, scale.value)) } })
  }
  return out
})
const slideOnlyComments = computed(() => curSlide.value ? threads.value.filter((th) => !th.root.resolved_at && th.root.anchor === slideAnchor(curSlide.value!.id)).length : 0)
function commentTarget(): string | null {
  if (!curSlide.value) return null
  return single.value ? elementAnchor(curSlide.value.id, single.value.id) : slideAnchor(curSlide.value.id)
}
function startComment() {
  const a = commentTarget()
  if (a) window.dispatchEvent(new CustomEvent('looty:comment-anchor', { detail: { anchor: a } }))
}
function openThreadsAt(anchor: string) {
  const th = threads.value.find((x) => !x.root.resolved_at && x.root.anchor === anchor)
  if (th) window.dispatchEvent(new CustomEvent('looty:comment-open', { detail: { id: th.root.id } }))
}
/** Un fil est choisi dans le panneau : on affiche sa diapositive et on sélectionne son élément. */
function onGoto(e: Event) {
  const p = parseAnchor((e as CustomEvent).detail?.anchor)
  const t = anchorTarget((e as CustomEvent).detail?.anchor, slides.value)
  if (!p || t.state === 'missing') return
  cur.value = p.slide
  if (p.kind === 'element') nextTick(() => { sel.value = [p.element] })
}
onMounted(() => window.addEventListener('looty:slide-goto', onGoto))
onBeforeUnmount(() => window.removeEventListener('looty:slide-goto', onGoto))
const outline = computed(() => slides.value.map((s) => ({ id: s.id, elements: s.elements.map((e) => ({ id: e.id, label: e.alt || t(`slides.types.${e.type}`) })) })))
watch(() => JSON.stringify(outline.value), () => emit('outline', outline.value), { immediate: true })

// --- Sections du rail ---
const groups = computed(() => groupSlides(slides.value))
const indexOf = computed(() => new Map(slides.value.map((s, i) => [s.id, i])))
const collapsed = ref<Set<string>>(new Set())
function toggleSection(id: string) {
  const next = new Set(collapsed.value)
  if (!next.delete(id)) next.add(id)
  collapsed.value = next
}
watch(cur, (id) => {
  const g = groups.value.find((x) => x.ids.includes(id))
  if (g?.start && collapsed.value.has(g.start)) toggleSection(g.start)
})
async function addSection() {
  if (!canWrite.value || !curSlide.value) return
  const id = curSlide.value.id
  const name = await promptDialog({ title: t('slides.collab.sectionName'), initial: curSlide.value.section || '', confirmLabel: t('common.save') })
  if (name) setSection(ydoc, id, name)
}
async function renameSection(start: string, title: string) {
  if (!canWrite.value) return
  const name = await promptDialog({ title: t('slides.collab.sectionName'), initial: title, confirmLabel: t('common.save') })
  if (name !== null) setSection(ydoc, start, name)
}

// --- Actions sur les diapositives ---
function addSlide() {
  if (!canWrite.value) return
  const id = createSlide(ydoc, { afterId: curSlide.value?.id })
  if (id) cur.value = id
  else toastLimit()
}
function copySlide() {
  if (!canWrite.value || !curSlide.value) return
  const id = duplicateSlide(ydoc, curSlide.value.id)
  if (id) cur.value = id
  else toastLimit()
}
function removeSlide(id = curSlide.value?.id) {
  if (!canWrite.value || !id) return
  const next = deleteSlide(ydoc, id)
  if (id === cur.value && next) cur.value = next
}
function shiftSlide(id: string, delta: number) {
  if (!canWrite.value) return
  const at = slides.value.findIndex((s) => s.id === id)
  const to = at + delta
  if (at < 0 || to < 0 || to >= slides.value.length) return
  moveSlide(ydoc, id, to)
}
function toastLimit() { toast.error(t('slides.limit')) }
const dragId = ref<string | null>(null)
const dropAt = ref<number | null>(null)
function onRailOver(e: DragEvent, i: number) {
  if (!dragId.value) return
  e.preventDefault()
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
  dropAt.value = e.clientY > r.top + r.height / 2 ? i + 1 : i
}
function onRailDrop(e: DragEvent) {
  e.preventDefault()
  const id = dragId.value
  const at = dropAt.value
  dragId.value = null
  dropAt.value = null
  if (!id || at === null || !canWrite.value) return
  const from = slides.value.findIndex((s) => s.id === id)
  moveSlide(ydoc, id, from < at ? at - 1 : at)
}
function onRailKey(e: KeyboardEvent, id: string) {
  if (!canWrite.value) return
  if (e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) { e.preventDefault(); shiftSlide(id, e.key === 'ArrowUp' ? -1 : 1) }
  else if (e.key === 'Delete' || e.key === 'Backspace') { e.preventDefault(); removeSlide(id) }
}

// --- Ajout d'éléments ---
function place(w: number, h: number) {
  const n = (curSlide.value?.elements.length ?? 0) % 8
  return { x: Math.round((size.value.w - w) / 2) + n * 24, y: Math.round((size.value.h - h) / 2) + n * 24, w, h }
}
function insert(spec: Parameters<typeof addElement>[2]) {
  if (!canWrite.value || !curSlide.value) return null
  const id = addElement(ydoc, curSlide.value.id, spec)
  if (id) sel.value = [id]
  else toastLimit()
  undo.stopCapturing()
  return id
}
function addText() {
  const id = insert({ type: 'text', ...place(800, 140), props: { fontSize: 48, color: 'default', align: 'left' } })
  if (id) editingId.value = id
}
const addRect = () => insert({ type: 'rect', ...place(480, 270), props: { fill: 'indigo', stroke: 'none', strokeWidth: 0, radius: 16 } })
const addEllipse = () => insert({ type: 'ellipse', ...place(360, 360), props: { fill: 'teal', stroke: 'none', strokeWidth: 0 } })
const addLine = () => insert({ type: 'line', ...place(600, 24), props: { stroke: 'default', strokeWidth: 6 } })
const addArrow = () => insert({ type: 'arrow', ...place(600, 64), props: { stroke: 'default', strokeWidth: 8, head: 'end' } })
/** Bibliothèque de formes (#500) : la forme choisie est posée au centre de la diapositive. */
const shapeOpen = ref(false)
const addShape = (kind: ShapeKind) => insert({ type: 'shape', ...place(SHAPE_SIZE[kind].w, SHAPE_SIZE[kind].h), props: { kind, fill: 'indigo', stroke: 'none', strokeWidth: 0 } })
/** Deux éléments sélectionnés (hors connecteurs) peuvent être reliés. */
const canConnect = computed(() => selected.value.length === 2 && selected.value.every((e) => e.type !== 'connector'))
function connectSel() {
  if (!canWrite.value || !curSlide.value || !canConnect.value) return
  const [a, b] = sel.value.map((id) => selected.value.find((e) => e.id === id)).filter((e): e is SlideElement => !!e)
  if (!a || !b) return
  undo.stopCapturing()
  const id = addConnector(ydoc, curSlide.value.id, { from: a.id, to: b.id })
  undo.stopCapturing()
  if (id) { sel.value = [id]; say(t('slides.types.connector')) } else toastLimit()
}
const iconOpen = ref(false)
const addIcon = (name: string) => insert({ type: 'icon', ...place(200, 200), alt: name.replace(/([a-z0-9])([A-Z])/g, '$1 $2'), props: { name, color: 'default', strokeWidth: 2 } })
const addTable = () => {
  const id = insert({ type: 'table', ...place(960, 360), rows: 3, cols: 3, props: { fontSize: 32, color: 'default', header: true } })
  if (id) editingId.value = id
}
const addCode = () => {
  const id = insert({ type: 'code', ...place(960, 360), text: '', props: { language: 'plaintext', fontSize: 28 } })
  if (id) editingId.value = id
}
const addMath = () => {
  const id = insert({ type: 'math', ...place(960, 240), text: 'E = mc^2', props: { fontSize: 56, color: 'default' } })
  if (id) editingId.value = id
}
/** « Intégrer » (#496) : une vidéo ou une page / un projet de l'espace, posés au centre de la diapositive. */
const embedOpen = ref(false)
function addEmbed(v: { props: Record<string, string>; alt: string; kind: 'video' | 'page' }) {
  insert({ type: 'embed', ...(v.kind === 'video' ? place(960, 540) : place(960, 240)), alt: v.alt, props: v.props })
}
/** « Graphique » (#501) : insertion, ou modification des données du graphique sélectionné (double-clic, Entrée, panneau). */
const chartOpen = ref(false)
const chartEdit = ref<string | null>(null)
const chartInitial = computed(() => {
  const el = chartEdit.value ? curSlide.value?.elements.find((e) => e.id === chartEdit.value) : null
  return el ? { chart: String(el.props.chart ?? 'bar'), title: String(el.props.title ?? ''), data: String(el.props.data ?? '') } : null
})
function openChart(id: string | null = null) { if (!canWrite.value) return; chartEdit.value = id; chartOpen.value = true }
function saveChart(v: { props: Record<string, string> }) {
  if (chartEdit.value) { if (!selected.value.some((e) => e.id === chartEdit.value)) sel.value = [chartEdit.value]; patchSel({ props: { title: undefined, ...v.props } }) } else insert({ type: 'chart', ...place(1200, 700), alt: '', props: v.props })
}
const BLOCKS = ['table', 'code', 'math']
/** Cellule où se trouve le curseur dans le tableau en cours d'édition : les boutons de ligne et de colonne agissent dessus. */
const activeCell = ref<{ row: string; col: string } | null>(null)
function onTable(op: 'addRow' | 'addCol' | 'delRow' | 'delCol') {
  const el = selected.value.length === 1 && selected.value[0]!.type === 'table' ? selected.value[0]! : null
  if (!canWrite.value || !el) return
  const tbl = readTable(ydoc, slideId(), el.id)
  if (!tbl) return
  const cell = activeCell.value && tbl.rowIds.includes(activeCell.value.row) && tbl.colIds.includes(activeCell.value.col) ? activeCell.value : null
  const row = cell?.row ?? tbl.rowIds[tbl.rowIds.length - 1]!
  const col = cell?.col ?? tbl.colIds[tbl.colIds.length - 1]!
  undo.stopCapturing()
  if (op === 'addRow') { if (!addTableRow(ydoc, slideId(), el.id, row)) toast.error(t('slides.blocks.tableLimit')) }
  else if (op === 'addCol') { if (!addTableColumn(ydoc, slideId(), el.id, col)) toast.error(t('slides.blocks.tableLimit')) }
  else if (op === 'delRow') removeTableRow(ydoc, slideId(), el.id, row)
  else removeTableColumn(ydoc, slideId(), el.id, col)
  undo.stopCapturing()
}
const fileEl = ref<HTMLInputElement | null>(null)
async function onFile(e: Event) {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (file) await addImageFile(file)
}
/** Envoie l'image (pièce jointe de cette page) et l'insère à sa taille, bornée à la diapositive. */
async function addImageFile(file: File) {
  if (!file.type.startsWith('image/') || !canWrite.value) return
  const r = await uploadFile(file)
  const dims = await new Promise<{ w: number; h: number }>((res) => {
    const img = new window.Image()
    img.onload = () => res({ w: img.naturalWidth || 640, h: img.naturalHeight || 360 })
    img.onerror = () => res({ w: 640, h: 360 })
    img.src = r.url
  })
  const k = Math.min(1, 1000 / dims.w, 700 / dims.h)
  insert({ type: 'image', ...place(Math.round(dims.w * k), Math.round(dims.h * k)), alt: r.name, props: { src: r.url } })
}

// --- Sélection et manipulation au pointeur ---
type Drag =
  | { kind: 'move'; start: { x: number; y: number }; boxes: Map<string, Box>; others: Rect[]; sz: { w: number; h: number } }
  | { kind: 'resize'; handle: Handle; id: string; box: Box; start: { x: number; y: number } }
  | { kind: 'rotate'; id: string; center: { x: number; y: number } }
  | { kind: 'marquee'; start: { x: number; y: number }; base: string[] }
  | { kind: 'connect'; id: string; side: Side; box: Box; target: string | null; at: { x: number; y: number } }
let drag: Drag | null = null
/** Connecteur en cours de tracé depuis une poignée de côté : segment d'aperçu et élément visé. */
const connectPreview = ref<{ from: { x: number; y: number }; to: { x: number; y: number }; target: SlideElement | null; targetSide: Side | null } | null>(null)
/** Élément sous le pointeur (hors élément d'origine et connecteurs) où le connecteur peut s'accrocher. */
function connectTargetAt(e: PointerEvent, from: string): SlideElement | null {
  for (const n of document.elementsFromPoint(e.clientX, e.clientY)) {
    const host = (n as HTMLElement).closest?.('[data-el]') as HTMLElement | null
    const id = host?.dataset.el
    if (!id || id === from || host?.dataset.type === 'connector') continue
    const el = curSlide.value?.elements.find((x) => x.id === id)
    if (el) return el
  }
  return null
}
function onConnectDown(e: PointerEvent, side: Side) {
  const el = selected.value[0]
  if (!canWrite.value || selected.value.length !== 1 || !el || el.locked || el.type === 'connector') return
  e.stopPropagation()
  undo.stopCapturing()
  drag = { kind: 'connect', id: el.id, side, box: boxOf(el), target: null, at: sidePoint(boxOf(el), side) }
  connectPreview.value = { from: sidePoint(boxOf(el), side), to: sidePoint(boxOf(el), side), target: null, targetSide: null }
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
}
function finishConnect(d: Extract<Drag, { kind: 'connect' }>) {
  const slide = curSlide.value
  const prev = connectPreview.value
  connectPreview.value = null
  if (!slide || !canWrite.value) return
  let id: string | null = null
  if (prev?.target && prev.targetSide) id = addConnector(ydoc, slide.id, { from: d.id, to: prev.target.id, fromSide: d.side, toSide: prev.targetSide })
  else if (Math.hypot(d.at.x - sidePoint(d.box, d.side).x, d.at.y - sidePoint(d.box, d.side).y) > 40) id = addFreeConnector(ydoc, slide.id, { from: d.id, fromSide: d.side, to: d.at })
  if (id) { sel.value = [id]; say(t('slides.types.connector')) }
}
const guides = ref<Guide[]>([])
const marqueeRect = ref<Rect | null>(null)
const boxOf = (e: SlideElement): Box => ({ x: e.x, y: e.y, w: e.w, h: e.h, rotation: e.rotation })

function onStageDown(e: PointerEvent) {
  if (e.button !== 0 || !curSlide.value) return
  const target = e.target as HTMLElement
  if (target.closest('[data-handle]')) return
  const elNode = target.closest('[data-el]') as HTMLElement | null
  const id = elNode?.dataset.el
  if (editingId.value && id === editingId.value) return
  if (editingId.value) editingId.value = null
  if (cropId.value) cropId.value = null
  ;(document.activeElement as HTMLElement | null)?.blur?.()
  const p = toCanvas(e)
  const slide = curSlide.value
  if (id) {
    const el = slide.elements.find((x) => x.id === id)
    if (!el) return
    let next = sel.value
    if (e.shiftKey || e.ctrlKey || e.metaKey) next = sel.value.includes(id) ? sel.value.filter((i) => i !== id) : [...sel.value, id]
    else if (!sel.value.includes(id)) next = [id]
    sel.value = expandGroups(slide.elements, next)
    if (!canWrite.value || !sel.value.length) return
    const moving = slide.elements.filter((x) => sel.value.includes(x.id) && !x.locked)
    if (!moving.length) return
    undo.stopCapturing()
    drag = {
      kind: 'move', start: p, boxes: new Map(moving.map((x) => [x.id, boxOf(x)])),
      others: slide.elements.filter((x) => !sel.value.includes(x.id)).map((x) => rotatedBounds(boxOf(x))), sz: size.value,
    }
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  } else {
    const base = e.shiftKey ? sel.value : []
    sel.value = base
    if (!canWrite.value) return
    drag = { kind: 'marquee', start: p, base }
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  }
}
function onHandleDown(e: PointerEvent, handle: Handle | 'rotate') {
  const el = selected.value[0]
  if (!canWrite.value || selected.value.length !== 1 || !el || el.locked) return
  e.stopPropagation()
  undo.stopCapturing()
  const p = toCanvas(e)
  if (handle === 'rotate') drag = { kind: 'rotate', id: el.id, center: { x: el.x + el.w / 2, y: el.y + el.h / 2 } }
  else drag = { kind: 'resize', handle, id: el.id, box: boxOf(el), start: p }
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
}
function onStageMove(e: PointerEvent) {
  if (inGesture()) return
  const p = toCanvas(e)
  pointer = { x: Math.round(p.x), y: Math.round(p.y) }
  announce()
  if (!drag || !curSlide.value) return
  const slideId = curSlide.value.id
  if (drag.kind === 'move') {
    let dx = p.x - drag.start.x
    let dy = p.y - drag.start.y
    const startBounds = boundsOf([...drag.boxes.values()])!
    guides.value = []
    if (grid.value && !e.altKey) {
      const g = snapMove(startBounds, dx, dy)
      dx = g.dx
      dy = g.dy
    } else if (!e.altKey) {
      const s = snap({ ...startBounds, x: startBounds.x + dx, y: startBounds.y + dy }, drag.others, drag.sz, 8 / Math.max(0.1, scale.value))
      dx += s.dx
      dy += s.dy
      guides.value = s.guides
    }
    updateElements(ydoc, slideId, new Map([...drag.boxes].map(([id, b]) => [id, { x: Math.round(b.x + dx), y: Math.round(b.y + dy) }])))
  } else if (drag.kind === 'resize') {
    const rid = drag.id
    const el = curSlide.value.elements.find((x) => x.id === rid)
    const r = resizeBox(drag.box, drag.handle, p.x - drag.start.x, p.y - drag.start.y, { keepRatio: e.shiftKey || el?.type === 'image', fromCenter: e.altKey })
    const g = grid.value && !e.altKey && !el?.rotation ? snapRect(r) : r
    updateElement(ydoc, slideId, drag.id, { x: Math.round(g.x), y: Math.round(g.y), w: Math.round(g.w), h: Math.round(g.h) })
  } else if (drag.kind === 'rotate') {
    updateElement(ydoc, slideId, drag.id, { rotation: normalizeAngle(angleFromCenter(drag.center, p), e.shiftKey ? 15 : 1) })
  } else if (drag.kind === 'connect') {
    const target = connectTargetAt(e, drag.id)
    drag.at = { x: Math.round(p.x), y: Math.round(p.y) }
    connectPreview.value = { from: sidePoint(drag.box, drag.side), to: drag.at, target, targetSide: target ? nearestSide(boxOf(target), p) : null }
  } else {
    const rect = { x: drag.start.x, y: drag.start.y, w: p.x - drag.start.x, h: p.y - drag.start.y }
    marqueeRect.value = { x: Math.min(rect.x, rect.x + rect.w), y: Math.min(rect.y, rect.y + rect.h), w: Math.abs(rect.w), h: Math.abs(rect.h) }
    const hit = marquee(rect, curSlide.value.elements.map((x) => ({ id: x.id, box: boxOf(x) })))
    sel.value = expandGroups(curSlide.value.elements, [...new Set([...drag.base, ...hit])])
  }
}
function onStageUp() {
  const d = drag
  drag = null
  if (d?.kind === 'connect') finishConnect(d)
  guides.value = []
  marqueeRect.value = null
  undo.stopCapturing()
}
function onStageLeave() {
  pointer = null
  if (cur.value) provider.setAwarenessField('slides', { slide: cur.value, sel: sel.value })
}
/**
 * Élément sous un clic. Le cadre capte le pointeur pendant un glissement : le navigateur lui envoie alors le
 * clic et le double-clic au lieu de l'élément, d'où le repli sur ce qui se trouve réellement sous le curseur.
 */
function elementAtEvent(e: MouseEvent): string | undefined {
  const direct = (e.target as HTMLElement | null)?.closest?.('[data-el]')?.getAttribute('data-el')
  if (direct) return direct
  for (const n of document.elementsFromPoint(e.clientX, e.clientY)) {
    const id = (n as HTMLElement).closest?.('[data-el]')?.getAttribute('data-el')
    if (id) return id
  }
  return undefined
}
const isEditable = (type: string) => type === 'text' || BLOCKS.includes(type)
function onDouble(e: MouseEvent) {
  if (!canWrite.value) return
  const el = curSlide.value?.elements.find((x) => x.id === elementAtEvent(e))
  if (el && el.type === 'chart' && !el.locked) { sel.value = [el.id]; openChart(el.id); return }
  if (el && isEditable(el.type) && !el.locked) { sel.value = [el.id]; editingId.value = el.id }
  else if (el?.type === 'image' && !el.locked) { sel.value = [el.id]; startCrop() }
}

// --- Actions du panneau et du clavier ---
const slideId = () => curSlide.value?.id ?? ''
/** Un avertissement du vérificateur : ouvre la diapositive et sélectionne l'élément (la sélection suit le changement de diapositive). */
async function onA11ySelect(toSlide: string, elementId: string) {
  editingId.value = null
  if (cur.value !== toSlide) { cur.value = toSlide; await nextTick() }
  const els = slides.value.find((s) => s.id === toSlide)?.elements ?? []
  sel.value = els.some((e) => e.id === elementId) ? expandGroups(els, [elementId]) : []
}
function patchSel(p: ElementPatch) {
  if (!canWrite.value || !curSlide.value) return
  const ids = p.locked !== undefined ? sel.value : selected.value.filter((e) => !e.locked).map((e) => e.id)
  undo.stopCapturing()
  updateElements(ydoc, slideId(), new Map(ids.map((i) => [i, p])))
}
/** Réglages d'image de l'inspecteur : seuls les éléments image de la sélection les reçoivent. */
function patchImages(p: ElementPatch) {
  if (!canWrite.value || !curSlide.value) return
  const ids = selected.value.filter((e) => e.type === 'image' && !e.locked).map((e) => e.id)
  if (!ids.length) return
  undo.stopCapturing()
  updateElements(ydoc, slideId(), new Map(ids.map((i) => [i, p])))
}
function removeSel() {
  if (!canWrite.value || !sel.value.length) return
  deleteElements(ydoc, slideId(), sel.value.filter((i) => !selected.value.find((e) => e.id === i)?.locked))
  sel.value = []
  editingId.value = null
}
function dupSel() {
  if (!canWrite.value || !sel.value.length) return
  undo.stopCapturing()
  sel.value = duplicateElements(ydoc, slideId(), sel.value)
  say(t('slides.duplicate'))
}
const onZ = (m: ZMove) => { if (canWrite.value && sel.value.length) { moveZ(ydoc, slideId(), sel.value, m); say(t(`slides.${{ front: 'toFront', forward: 'forward', backward: 'backward', back: 'toBack' }[m]}`)) } }
const onAlign = (m: AlignMode) => { if (canWrite.value && sel.value.length) { alignElements(ydoc, slideId(), sel.value, m); say(t(`slides.align${m[0]!.toUpperCase()}${m.slice(1)}`)) } }
const onDistribute = (a: 'x' | 'y') => canWrite.value && distributeElements(ydoc, slideId(), sel.value, a)
const onGroup = () => { if (canWrite.value && groupElements(ydoc, slideId(), sel.value)) say(t('slides.group')) }
const onUngroup = () => { if (canWrite.value && sel.value.length) { ungroupElements(ydoc, slideId(), sel.value); say(t('slides.ungroup')) } }

// --- Presse-papiers système (ADR 0023, issue #495) ---
// Les événements copy, cut et paste du navigateur portent le contenu : un JSON Looty versionné (type MIME propre et
// repli text/plain avec marqueur) qui passe d'une présentation à l'autre, ou, venant de l'extérieur, du texte ou une image.
let lastRaw = ''
let pasteN = 0
/** Le copier-coller est pour le canevas : pas dans un champ de saisie, ni pendant l'édition d'un texte, ni sur une sélection de texte de la page. */
function clipFor(e: Event): boolean {
  const el = e.target as HTMLElement | null
  if (el?.closest?.('input, textarea, select, [contenteditable="true"]')) return false
  if (!root.value || !root.value.getClientRects().length) return false
  if (!root.value.contains(el) && el !== document.body) return false
  return !editingId.value && !window.getSelection()?.toString()
}
/** Éléments sélectionnés, sinon la diapositive affichée. */
function clipPayload(): ClipPayload | null {
  if (sel.value.length) return copyElements(ydoc, slideId(), sel.value, props.pageId)
  return curSlide.value ? copySlides(ydoc, [curSlide.value.id], props.pageId) : null
}
function onCopy(e: ClipboardEvent, cut = false) {
  if (!clipFor(e) || !e.clipboardData) return
  const payload = clipPayload()
  if (!payload) return
  const enc = encodeClip(payload)
  e.preventDefault()
  if (!enc) { toastLimit(); return }
  e.clipboardData.setData(CLIP_MIME, enc.json)
  e.clipboardData.setData('text/plain', enc.text)
  lastRaw = ''
  pasteN = 0
  say(t(payload.kind === 'slides' ? 'slides.clip.copiedSlide' : 'slides.clip.copied', { count: payload.elements.length }))
  if (cut && canWrite.value) {
    if (payload.kind === 'slides') removeSlide()
    else removeSel()
  }
}
/** Images d'une présentation copiée ailleurs : recopiées comme pièces jointes de celle-ci (l'accès à un fichier suit sa page). */
async function rehost(p: ClipPayload): Promise<ClipPayload> {
  const srcs = clipImageSources(p)
  if (!srcs.length || (p.page === props.pageId && (!p.origin || p.origin === location.origin))) return p
  const map = new Map<string, string | null>()
  await Promise.all(srcs.map(async (src) => {
    try {
      if (p.origin && p.origin !== location.origin) throw new Error('origin')
      const res = await fetch(src, { credentials: 'same-origin' })
      if (!res.ok) throw new Error('fetch')
      const blob = await res.blob()
      const video = blob.type.startsWith('video/')
      if ((!video && !blob.type.startsWith('image/')) || blob.size > (video ? 200 : 10) * 1024 * 1024) throw new Error('type')
      map.set(src, (await uploadFile(new File([blob], src.split('/').pop() || 'image', { type: blob.type }))).url)
    } catch { map.set(src, null) }
  }))
  const lost = [...map.values()].filter((v) => v === null).length
  if (lost) toast.error(t('slides.clip.imagesLost', { count: lost }))
  return remapImages(p, map)
}
async function pasteLooty(payload: ClipPayload, raw: string) {
  const target = slideId()
  const afterId = curSlide.value?.id ?? null
  const p = await rehost(payload)
  if (!canWrite.value) return
  undo.stopCapturing()
  if (p.kind === 'slides') {
    const ids = pasteSlides(ydoc, afterId, p)
    if (ids.length < p.slides.length) toastLimit()
    if (ids[0]) cur.value = ids[0]
    say(t('slides.clip.pastedSlides', { count: ids.length }))
  } else {
    if (!slides.value.some((s) => s.id === target)) return
    const same = p.page === props.pageId && p.slide === target
    pasteN = raw === lastRaw ? pasteN + 1 : 1
    lastRaw = raw
    const ids = pasteElements(ydoc, target, p, same ? 24 * pasteN : 0, same ? 24 * pasteN : 0)
    if (ids.length < p.elements.length) toastLimit()
    if (target === cur.value) sel.value = expandGroups(curSlide.value?.elements ?? [], ids)
    say(t('slides.clip.pasted', { count: ids.length }))
  }
  undo.stopCapturing()
}
function onPaste(e: ClipboardEvent) {
  if (!clipFor(e) || !e.clipboardData) return
  const dt = e.clipboardData
  const raw = dt.getData(CLIP_MIME) || dt.getData('text/plain')
  const image = [...dt.files].find((f) => f.type.startsWith('image/'))
  if (!raw && !image) return
  e.preventDefault()
  if (!canWrite.value) return
  const r = raw ? decodeClip(raw) : null
  if (r?.ok) { void pasteLooty(r.payload, raw); return }
  if (r && r.reason !== 'not-looty') { toast.error(t(`slides.clip.${r.reason === 'newer' ? 'newer' : r.reason === 'too-large' ? 'tooLarge' : 'invalid'}`)); return }
  // Venu de l'extérieur : du texte devient une zone de texte, une image est envoyée puis insérée.
  const txt = raw.trim()
  if (txt) insert({ type: 'text', ...place(800, 140), text: txt.slice(0, MAX_TEXT), props: { fontSize: 48, color: 'default', align: 'left' } })
  else if (image) void addImageFile(image)
}
const onCut = (e: ClipboardEvent) => onCopy(e, true)
const onBackground = (v: string) => canWrite.value && curSlide.value && setSlideBackground(ydoc, curSlide.value.id, v)
function onRestore(snapshot: Y.Doc) {
  if (!canWrite.value) return
  editingId.value = null
  undo.stopCapturing()
  if (!restoreFrom(ydoc, snapshot)) toast.error(t('slides.newerFormat'))
  undo.stopCapturing()
}
function doUndo() { if (canWrite.value) { editingId.value = null; undo.undo() } }
function doRedo() { if (canWrite.value) { editingId.value = null; undo.redo() } }

function onKey(e: KeyboardEvent) {
  if (e.defaultPrevented) return
  const t0 = e.target as HTMLElement | null
  if (t0?.closest('input, textarea, select, [contenteditable="true"]')) return
  if (!root.value?.contains(t0) && t0 !== document.body) return
  const mod = e.ctrlKey || e.metaKey
  const k = e.key.toLowerCase()
  if (mod && k === 'z') { e.preventDefault(); e.shiftKey ? doRedo() : doUndo(); return }
  if (mod && k === 'y') { e.preventDefault(); doRedo(); return }
  if (mod && (e.key === '+' || e.key === '=')) { e.preventDefault(); zoomBy(1); return }
  if (mod && (e.key === '-' || e.key === '_')) { e.preventDefault(); zoomBy(-1); return }
  if (mod && e.key === '0') { e.preventDefault(); zoom.value = 'fit'; return }
  if (mod && k === 'a' && curSlide.value) { e.preventDefault(); sel.value = curSlide.value.elements.map((x) => x.id); return }
  if (mod && k === 'd') { e.preventDefault(); dupSel(); return }
  // Copier, couper et coller passent par les événements copy, cut et paste (presse-papiers système).
  if (mod && k === 'g') { e.preventDefault(); e.shiftKey ? onUngroup() : onGroup(); return }
  const act = canWrite.value && sel.value.length ? keyAction(e) : null
  if (act) { e.preventDefault(); if (act.kind === 'z') onZ(act.move); else onAlign(act.mode); return }
  if (e.key === 'Escape') { sel.value = []; return }
  if (e.key === 'Tab' && !mod && !e.altKey) { onTab(e, t0); return }
  if (e.key === 'Delete' || e.key === 'Backspace') { if (sel.value.length) { e.preventDefault(); removeSel() } return }
  const onCanvas = t0 === document.body || t0 === root.value || !!t0?.closest('.frame')
  if (e.key === 'Enter' && onCanvas && selected.value.length === 1 && selected.value[0]!.type === 'chart' && canWrite.value && !selected.value[0]!.locked) { e.preventDefault(); openChart(selected.value[0]!.id); return }
  if (e.key === 'Enter' && onCanvas && selected.value.length === 1 && selected.value[0]!.type === 'image' && canWrite.value) { e.preventDefault(); startCrop(); return }
  if (e.key === 'Enter' && onCanvas && selected.value.length === 1 && isEditable(selected.value[0]!.type) && canWrite.value) { e.preventDefault(); editingId.value = selected.value[0]!.id; return }
  const nudge = !mod && !e.altKey ? nudgeOf(e.key, e.shiftKey) : null
  if (nudge && sel.value.length && canWrite.value) {
    e.preventDefault()
    const moving = selected.value.filter((x) => !x.locked)
    updateElements(ydoc, slideId(), new Map(moving.map((x) => [x.id, { x: x.x + nudge.dx, y: x.y + nudge.dy }])))
    if (moving[0]) say(t('slides.kb.moved', { x: moving[0].x + nudge.dx, y: moving[0].y + nudge.dy }))
    return
  }
  if (e.altKey || mod) return
  const idx = slides.value.findIndex((s) => s.id === cur.value)
  if (e.key === 'PageDown' || (e.key === 'ArrowDown' && !sel.value.length)) { const n = slides.value[idx + 1]; if (n) { e.preventDefault(); cur.value = n.id } }
  else if (e.key === 'PageUp' || (e.key === 'ArrowUp' && !sel.value.length)) { const n = slides.value[idx - 1]; if (n) { e.preventDefault(); cur.value = n.id } }
  else if (e.key === 'Home') { cur.value = slides.value[0]?.id ?? cur.value }
  else if (e.key === 'End') { cur.value = slides.value[slides.value.length - 1]?.id ?? cur.value }
}
/** Tab et Maj+Tab sur le canevas : élément suivant ou précédent. En bout de liste la touche garde son rôle (le focus quitte le canevas). */
function onTab(e: KeyboardEvent, t0: HTMLElement | null) {
  if (!curSlide.value || !frameEl.value || !t0 || !frameEl.value.contains(t0)) return
  const from = (t0.closest('[data-kb]') as HTMLElement | null)?.dataset.kb ?? single.value?.id ?? null
  const next = nextElementId(curSlide.value.elements, from, e.shiftKey ? -1 : 1)
  if (!next) return
  e.preventDefault()
  const btn = frameEl.value.querySelector<HTMLElement>(`[data-kb="${next}"]`)
  if (btn) btn.focus()
  else sel.value = [next]
}
const root = ref<HTMLElement | null>(null)
const frameEl = ref<HTMLElement | null>(null)
/** Fin de l'édition d'un élément : le focus revient au canevas s'il n'est allé nulle part ailleurs (Échap), pour que le clavier continue. */
function endEdit() {
  editingId.value = null
  void nextTick(() => {
    const a = document.activeElement
    if (!a || a === document.body) frameEl.value?.focus({ preventScroll: true })
  })
}
onMounted(() => {
  window.addEventListener('keydown', onKey)
  window.addEventListener('copy', onCopy)
  window.addEventListener('cut', onCut)
  window.addEventListener('paste', onPaste)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
  window.removeEventListener('copy', onCopy)
  window.removeEventListener('cut', onCut)
  window.removeEventListener('paste', onPaste)
  ro?.disconnect()
  if (raf) cancelAnimationFrame(raf)
  recovery.stop()
  undo.destroy()
  provider.destroy()
  ydoc.destroy()
})

// --- Géométrie de la sélection (repère logique) ---
const single = computed(() => (selected.value.length === 1 ? selected.value[0]! : null))
const multiBounds = computed(() => (selected.value.length > 1 ? boundsOf(selected.value.map(boxOf)) : null))
const handleSize = computed(() => 14 / Math.max(0.1, scale.value))
const hpos = (h: Handle, el: SlideElement) => {
  const x = h.includes('w') ? 0 : h.includes('e') ? el.w : el.w / 2
  const y = h.includes('n') ? 0 : h.includes('s') ? el.h : el.h / 2
  return { left: `${x - handleSize.value / 2}px`, top: `${y - handleSize.value / 2}px`, width: `${handleSize.value}px`, height: `${handleSize.value}px` }
}
/** Poignée de connecteur : un rond posé à l'extérieur du milieu de chaque côté (dans le repère tourné du cadre). */
const connectPos = (s: Side, el: SlideElement) => {
  const d = handleSize.value
  const off = d * 1.5
  const x = s === 'left' ? -off : s === 'right' ? el.w + off : el.w / 2
  const y = s === 'top' ? -off : s === 'bottom' ? el.h + off : el.h / 2
  return { left: `${x - d / 2}px`, top: `${y - d / 2}px`, width: `${d}px`, height: `${d}px`, cursor: 'crosshair' }
}
const cursors: Record<Handle, string> = { nw: 'nwse-resize', se: 'nwse-resize', ne: 'nesw-resize', sw: 'nesw-resize', n: 'ns-resize', s: 'ns-resize', e: 'ew-resize', w: 'ew-resize' }
const frag = (id: string) => textOf(ydoc, slideId(), id)
const textStyleOf = (e: SlideElement) => ({
  fontSize: `${typeof e.props.fontSize === 'number' ? e.props.fontSize : 48}px`,
  textAlign: (typeof e.props.align === 'string' ? e.props.align : 'left') as string,
})
defineExpose({ undo: doUndo, redo: doRedo })
</script>

<template>
  <div ref="root" class="deck" :class="{ ro: !canWrite }" tabindex="-1">
    <p class="sr" role="status" aria-live="polite" aria-atomic="true" data-live>{{ live }}</p>
    <p :id="`kbhint-${pageId}`" class="sr">{{ t('slides.kb.hint') }}</p>
    <nav class="rail" :aria-label="t('slides.slides')">
      <div v-if="canWrite" class="rail-head">
        <button type="button" class="rb primary" @click="addSlide"><Plus :size="15" /> {{ t('slides.newSlide') }}</button>
        <button type="button" class="rb" :title="t('slides.duplicateSlide')" :aria-label="t('slides.duplicateSlide')" @click="copySlide"><Copy :size="15" /></button>
        <button type="button" class="rb" :title="t('slides.moveUp')" :aria-label="t('slides.moveUp')" :disabled="slides[0]?.id === cur" @click="shiftSlide(cur, -1)"><ChevronUp :size="15" /></button>
        <button type="button" class="rb" :title="t('slides.moveDown')" :aria-label="t('slides.moveDown')" :disabled="slides[slides.length - 1]?.id === cur" @click="shiftSlide(cur, 1)"><ChevronDown :size="15" /></button>
        <button type="button" class="rb" :title="t('slides.collab.addSection')" :aria-label="t('slides.collab.addSection')" data-add-section @click="addSection"><FolderPlus :size="15" /></button>
        <button type="button" class="rb danger" :title="t('slides.deleteSlide')" :aria-label="t('slides.deleteSlide')" @click="removeSlide()"><Trash2 :size="15" /></button>
      </div>
      <ol class="rail-list" @dragover.prevent @drop="onRailDrop">
        <template v-for="g in groups" :key="g.start ?? 'first'">
          <li v-if="g.start" class="rail-sec" data-section>
            <button type="button" class="sec-toggle" :aria-expanded="!collapsed.has(g.start)" :aria-label="g.title" @click="toggleSection(g.start)">
              <component :is="collapsed.has(g.start) ? ChevronRight : ChevronDown" :size="14" />
              <span class="sec-title truncate">{{ g.title }}</span>
              <span class="sec-n">{{ g.ids.length }}</span>
            </button>
            <button v-if="canWrite" type="button" class="sec-edit" :title="t('slides.collab.renameSection')" :aria-label="t('slides.collab.renameSection')" @click="renameSection(g.start, g.title)"><Pencil :size="12" /></button>
            <button v-if="canWrite" type="button" class="sec-edit" :title="t('slides.collab.removeSection')" :aria-label="t('slides.collab.removeSection')" data-remove-section @click="setSection(ydoc, g.start, '')"><X :size="12" /></button>
          </li>
          <template v-if="!g.start || !collapsed.has(g.start)">
            <li v-for="s in g.ids.map((id) => slides[indexOf.get(id)!]!)" :key="s.id" class="rail-item" :class="{ on: s.id === cur, before: dropAt === indexOf.get(s.id) && dragId, after: dropAt === slides.length && indexOf.get(s.id) === slides.length - 1 && dragId }">
              <button
                type="button" class="thumb" :aria-current="s.id === cur ? 'true' : undefined" :aria-label="t('slides.slideN', { n: indexOf.get(s.id)! + 1 })"
                :draggable="canWrite" @click="cur = s.id" @keydown="onRailKey($event, s.id)"
                @dragstart="dragId = s.id; ($event.dataTransfer as DataTransfer).effectAllowed = 'move'; ($event.dataTransfer as DataTransfer).setData('text/plain', s.id)"
                @dragover="onRailOver($event, indexOf.get(s.id)!)" @dragend="dragId = null; dropAt = null"
              >
                <span class="num">{{ indexOf.get(s.id)! + 1 }}</span>
                <span class="mini"><LazyThumb :doc="ydoc" :slide="s" :size="size" :tick="tick" /></span>
                <span v-if="slideComments(s.id)" class="cbadge" data-slide-comments :title="t('slides.collab.openComments', { count: slideComments(s.id) })"><MessageSquare :size="10" /> {{ slideComments(s.id) }}</span>
                <span v-if="peersOn(s.id).length" class="who" data-slide-peers>
                  <span v-for="p in peersOn(s.id).slice(0, 3)" :key="p.id" class="dot" :style="{ background: p.color }" :title="p.name">{{ initials(p.name) }}</span>
                  <span v-if="peersOn(s.id).length > 3" class="dot more">+{{ peersOn(s.id).length - 3 }}</span>
                </span>
              </button>
            </li>
          </template>
        </template>
      </ol>
    </nav>

    <section class="main">
      <div class="pbar"><PresentLauncher :doc="ydoc" :provider="provider" :page-id="pageId" :current-id="cur" :can-edit="canEdit" :ready="synced" /></div>
      <div class="bar" role="toolbar" :aria-label="t('slides.tools')">
        <template v-if="canWrite">
        <button type="button" class="tb" :title="t('slides.addText')" @click="addText"><Type :size="16" /><span>{{ t('slides.text') }}</span></button>
        <button type="button" class="tb" :title="t('slides.addRect')" :aria-label="t('slides.addRect')" @click="addRect"><Square :size="16" /></button>
        <button type="button" class="tb" :title="t('slides.addEllipse')" :aria-label="t('slides.addEllipse')" @click="addEllipse"><Circle :size="16" /></button>
        <button type="button" class="tb" :title="t('slides.addLine')" :aria-label="t('slides.addLine')" @click="addLine"><Minus :size="16" /></button>
        <button type="button" class="tb" :title="t('slides.collab.addArrow')" :aria-label="t('slides.collab.addArrow')" data-add-arrow @click="addArrow"><MoveRight :size="16" /></button>
        <button type="button" class="tb" :title="t('slides.shapes.add')" :aria-label="t('slides.shapes.add')" data-add-shape aria-haspopup="dialog" @click="shapeOpen = true"><Hexagon :size="16" /></button>
        <button type="button" class="tb" :title="canConnect ? t('slides.connector.add') : t('slides.connector.addNeed')" :aria-label="t('slides.connector.add')" :disabled="!canConnect" data-add-connector @click="connectSel"><Spline :size="16" /></button>
        <button type="button" class="tb" :title="t('slides.collab.addIcon')" :aria-label="t('slides.collab.addIcon')" data-add-icon @click="iconOpen = true"><Shapes :size="16" /></button>
        <button type="button" class="tb" :title="t('slides.blocks.addTable')" :aria-label="t('slides.blocks.addTable')" data-add-table @click="addTable"><TableIcon :size="16" /></button>
        <button type="button" class="tb" :title="t('slides.blocks.addCode')" :aria-label="t('slides.blocks.addCode')" data-add-code @click="addCode"><Code :size="16" /></button>
        <button type="button" class="tb" :title="t('slides.blocks.addMath')" :aria-label="t('slides.blocks.addMath')" data-add-math @click="addMath"><Sigma :size="16" /></button>
        <button type="button" class="tb" :title="t('slides.addImage')" @click="fileEl?.click()"><ImageIcon :size="16" /><span>{{ t('slides.image') }}</span></button>
        <input ref="fileEl" type="file" accept="image/*" hidden @change="onFile" />
        <button type="button" class="tb" :title="t('slides.embed.add')" data-add-embed aria-haspopup="dialog" @click="embedOpen = true"><Clapperboard :size="16" /><span>{{ t('slides.embed.button') }}</span></button>
        <button type="button" class="tb" :title="t('slides.chart.add')" data-add-chart aria-haspopup="dialog" @click="openChart()"><ChartColumn :size="16" /><span>{{ t('slides.chart.button') }}</span></button>
        <span class="sep" />
        <button type="button" class="tb" :title="t('slides.undo')" :aria-label="t('slides.undo')" :disabled="!canUndo" @click="doUndo"><Undo2 :size="16" /></button>
        <button type="button" class="tb" :title="t('slides.redo')" :aria-label="t('slides.redo')" :disabled="!canRedo" @click="doRedo"><Redo2 :size="16" /></button>
        <span class="sep" />
        </template>
        <button v-if="canComment" type="button" class="tb" :title="single ? t('slides.collab.commentElement') : t('slides.collab.commentSlide')" :aria-label="single ? t('slides.collab.commentElement') : t('slides.collab.commentSlide')" data-add-comment @click="startComment"><MessageSquarePlus :size="16" /></button>
        <span class="spacer" />
        <button type="button" class="tb" :class="{ on: grid }" :title="t('slides.collab.grid')" :aria-label="t('slides.collab.grid')" :aria-pressed="grid" data-grid @click="grid = !grid"><Grid3x3 :size="16" /></button>
        <button type="button" class="tb" :title="t('slides.collab.zoomOut')" :aria-label="t('slides.collab.zoomOut')" data-zoom-out @click="zoomBy(-1)"><ZoomOut :size="16" /></button>
        <button type="button" class="tb zoom" :title="t('slides.collab.fit')" :aria-label="t('slides.collab.fit')" data-zoom-fit @click="zoom = 'fit'">{{ zoom === 'fit' ? t('slides.collab.fitShort') : zoomPct }}</button>
        <button type="button" class="tb" :title="t('slides.collab.zoomIn')" :aria-label="t('slides.collab.zoomIn')" data-zoom-in @click="zoomBy(1)"><ZoomIn :size="16" /></button>
        <button type="button" class="tb zoom" :title="t('slides.collab.actualSize')" :aria-label="t('slides.collab.actualSize')" data-zoom-100 @click="setZoom(1)">100%</button>
      </div>
      <p v-if="newer" class="notice" role="status">{{ t('slides.newerFormat') }} <button type="button" class="tb" data-reload @click="reloadPage">{{ t('slides.reload') }}</button></p>
      <p v-else-if="!canEdit" class="notice" role="status">{{ t('slides.readOnly') }}</p>
      <div ref="stageBox" class="stagebox" @wheel="onWheel" @pointerdown.capture="onTouchDown" @pointermove.capture="onTouchMove" @pointerup.capture="onTouchUp" @pointercancel.capture="onTouchUp">
        <div v-if="!synced" class="loading"><UiSpinner /></div>
        <p v-else-if="!curSlide" class="empty">{{ t('slides.empty') }}</p>
        <div
          v-if="curSlide" ref="frameEl" class="frame" :style="frameStyle" role="group" tabindex="0" :aria-label="t('slides.canvasLabel', { n: slides.findIndex((s) => s.id === curSlide!.id) + 1 })" :aria-describedby="`kbhint-${pageId}`"
          @pointerdown="onStageDown" @pointermove="onStageMove" @pointerup="onStageUp" @pointercancel="onStageUp" @pointerleave="onStageLeave" @dblclick="onDouble"
        >
          <SlideView ref="view" :doc="ydoc" :slide="curSlide" :size="size" :tick="tick" mode="edit" :editing-id="editingId" :live-ids="liveIds">
            <template #editor="{ el, textStyle }">
              <TextEdit
                v-if="frag(el.id)" :key="`${el.id}:${el.id === editingId ? 'w' : 'r'}:${fragKey(frag(el.id))}`" :fragment="frag(el.id)!" :provider="provider" :user="user" :readonly="el.id !== editingId"
                :text-style="{ ...textStyle, ...textStyleOf(el) }" @done="endEdit" @editor="textEditor = $event"
              />
            </template>
            <template #edit="{ el }">
              <ElementEdit :doc="ydoc" :slide-id="curSlide.id" :el="el" :tick="tick" @done="endEdit" @undo="doUndo" @redo="doRedo" @cell="activeCell = $event" />
            </template>
            <div v-if="grid" class="grid-ov" :style="{ backgroundSize: `${GRID}px ${GRID}px`, '--lw': `${Math.max(1, 1 / Math.max(0.1, scale))}px` }" />
            <!-- Sélection des autres personnes -->
            <div v-for="b in peerBoxes" :key="b.key" class="peer-box" :style="b.style">
              <span class="peer-tag" :class="{ editing: b.editing }" :style="{ background: b.color, fontSize: `${12 / Math.max(0.1, scale)}px` }">{{ b.name }}<template v-if="b.editing"> · {{ t('slides.collab.editing') }}</template></span>
            </div>
            <template v-for="p in peersHere" :key="`c${p.id}`">
              <div v-if="p.x !== undefined && p.y !== undefined" class="peer-cursor" :style="{ left: `${p.x}px`, top: `${p.y}px`, '--c': p.color, '--k': 1 / Math.max(0.1, scale) }"><span>{{ p.name }}</span></div>
            </template>
            <!-- Ma sélection : cadre, poignées de redimensionnement et de rotation -->
            <ImageCrop v-if="cropEl && typeof cropEl.props.src === 'string'" :key="cropEl.id" :el="cropEl" :src="cropEl.props.src" :scale="scale" @change="onCrop" @done="endCrop" />
            <template v-if="canWrite && !editingId && !cropEl">
              <div v-if="single" class="sel" :style="{ left: `${single.x}px`, top: `${single.y}px`, width: `${single.w}px`, height: `${single.h}px`, transform: `rotate(${single.rotation}deg)`, outlineWidth: `${2 / Math.max(0.1, scale)}px` }">
                <template v-if="!single.locked && single.type !== 'connector'">
                  <span v-for="h in HANDLES" :key="h" class="handle" data-handle :style="{ ...hpos(h, single), cursor: cursors[h] }" @pointerdown="onHandleDown($event, h)" @pointermove.stop="onStageMove" @pointerup.stop="onStageUp" />
                  <span class="handle rot" data-handle :style="{ left: `${single.w / 2 - handleSize / 2}px`, top: `${-handleSize * 3.4}px`, width: `${handleSize}px`, height: `${handleSize}px` }" @pointerdown="onHandleDown($event, 'rotate')" @pointermove.stop="onStageMove" @pointerup.stop="onStageUp" />
                  <!-- Poignées de connecteur : tirer depuis le milieu d'un côté jusqu'à un autre élément -->
                  <span
                    v-for="s in SIDES" :key="s" class="handle conn" data-handle :data-connect="s" :title="t('slides.connector.handle', { side: t(`slides.connector.side.${s}`) })"
                    :style="connectPos(s, single)" @pointerdown="onConnectDown($event, s)" @pointermove.stop="onStageMove" @pointerup.stop="onStageUp"
                  />
                </template>
              </div>
              <template v-else-if="multiBounds">
                <div v-for="e in selected" :key="e.id" class="sel thin" :style="{ left: `${e.x}px`, top: `${e.y}px`, width: `${e.w}px`, height: `${e.h}px`, transform: `rotate(${e.rotation}deg)`, outlineWidth: `${1.5 / Math.max(0.1, scale)}px` }" />
                <div class="sel multi" :style="{ left: `${multiBounds.x}px`, top: `${multiBounds.y}px`, width: `${multiBounds.w}px`, height: `${multiBounds.h}px`, outlineWidth: `${2 / Math.max(0.1, scale)}px` }" />
              </template>
            </template>
            <!-- Connecteur en cours de tracé : segment d'aperçu et élément visé -->
            <template v-if="connectPreview">
              <svg class="conn-prev" :width="size.w" :height="size.h" aria-hidden="true">
                <line :x1="connectPreview.from.x" :y1="connectPreview.from.y" :x2="connectPreview.to.x" :y2="connectPreview.to.y" :stroke-width="3 / Math.max(0.1, scale)" :stroke-dasharray="`${8 / Math.max(0.1, scale)} ${6 / Math.max(0.1, scale)}`" />
              </svg>
              <div v-if="connectPreview.target" class="sel conn-target" data-connect-target :style="{ left: `${connectPreview.target.x}px`, top: `${connectPreview.target.y}px`, width: `${connectPreview.target.w}px`, height: `${connectPreview.target.h}px`, transform: `rotate(${connectPreview.target.rotation}deg)`, outlineWidth: `${3 / Math.max(0.1, scale)}px` }" />
            </template>
            <div v-if="kbFocusEl" class="kbring" data-kb-ring :style="{ left: `${kbFocusEl.x}px`, top: `${kbFocusEl.y}px`, width: `${kbFocusEl.w}px`, height: `${kbFocusEl.h}px`, transform: `rotate(${kbFocusEl.rotation}deg)`, outlineWidth: `${3 / Math.max(0.1, scale)}px`, outlineOffset: `${4 / Math.max(0.1, scale)}px` }" />
            <button v-for="b in elementBubbles" :key="`cb${b.id}`" type="button" class="cbubble" data-el-comments :style="b.style" :aria-label="t('slides.collab.openComments', { count: b.n })" @pointerdown.stop @click.stop="openThreadsAt(elementAnchor(curSlide.id, b.id))"><MessageSquare :size="12" /> {{ b.n }}</button>
            <button v-if="slideOnlyComments" type="button" class="cbubble slide" data-slide-bubble :style="{ left: '0px', top: '0px', '--k': String(1 / Math.max(0.1, scale)) }" :aria-label="t('slides.collab.openComments', { count: slideOnlyComments })" @pointerdown.stop @click.stop="openThreadsAt(slideAnchor(curSlide.id))"><MessageSquare :size="12" /> {{ slideOnlyComments }}</button>
            <div v-for="(g, i) in guides" :key="`g${i}`" class="guide" :style="g.axis === 'x' ? { left: `${g.pos}px`, top: `${g.from}px`, width: `${2 / Math.max(0.1, scale)}px`, height: `${g.to - g.from}px` } : { top: `${g.pos}px`, left: `${g.from}px`, height: `${2 / Math.max(0.1, scale)}px`, width: `${g.to - g.from}px` }" />
            <div v-if="marqueeRect" class="marquee" :style="{ left: `${marqueeRect.x}px`, top: `${marqueeRect.y}px`, width: `${marqueeRect.w}px`, height: `${marqueeRect.h}px`, outlineWidth: `${1.5 / Math.max(0.1, scale)}px` }" />
          </SlideView>
          <!-- Éléments atteignables au clavier : un bouton invisible par élément -->
          <ul class="kb" :aria-label="t('slides.kb.list')">
            <li v-for="e in curSlide.elements" :key="e.id">
              <button type="button" :data-kb="e.id" :aria-pressed="sel.includes(e.id)" @focus="onKbFocus(e.id)" @blur="kbFocus = null" @click="onKbClick(e.id)">{{ describe(e) }}</button>
            </li>
          </ul>
        </div>
      </div>
    </section>

    <Inspector
      v-if="curSlide" :slide="curSlide" :selected="selected" :can-write="canWrite" :text-editor="editingId ? textEditor : null"
      :theme="deckTheme" @theme="onTheme" @patch="patchSel" @patch-images="patchImages" @background="onBackground" @z="onZ" @align="onAlign" @distribute="onDistribute" @group="onGroup" @ungroup="onUngroup" @duplicate="dupSel" @delete="removeSel" @table="onTable" @chart="openChart(single?.id ?? null)" @crop="startCrop" @replace="replaceOpen = true"
    >
      <PresentPanel :doc="ydoc" :slide="curSlide" :selected="selected" :tick="tick" :can-write="canWrite" />
      <A11yPanel :doc="ydoc" :slides="slides" :tick="tick" :can-write="canWrite" :selected-id="selected.length === 1 ? selected[0]!.id : null" @select="onA11ySelect" />
    </Inspector>
    <SlidesHistory v-model:open="historyOpen" :page-id="pageId" :doc="ydoc" :can-edit="canWrite" @restore="onRestore" />
    <IconPicker v-model:open="iconOpen" @pick="addIcon" />
    <ChartDialog v-if="canWrite" v-model:open="chartOpen" :initial="chartInitial" @save="saveChart" />
    <ShapePicker v-if="canWrite" v-model:open="shapeOpen" @pick="addShape" />
    <EmbedDialog v-if="canWrite" v-model:open="embedOpen" :page-id="pageId" @insert="addEmbed" />
    <ImageReplaceDialog v-if="canWrite" v-model:open="replaceOpen" :candidates="imageChoices" :current="typeof single?.props.src === 'string' ? single.props.src : ''" @pick="replaceWith($event.src, $event.name)" @upload="replaceUpload" />
  </div>
</template>

<style scoped>
.pbar { display: flex; padding: 10px 16px 0; }
.deck { flex: 1; min-height: 0; display: grid; grid-template-columns: 188px minmax(0, 1fr) 260px; background: var(--bg); outline: none; }
.rail { display: flex; flex-direction: column; min-height: 0; border-right: 1px solid var(--border); background: var(--bg-sidebar); }
.rail-head { display: flex; flex-wrap: wrap; gap: 4px; padding: 10px; border-bottom: 1px solid var(--border); }
.rb { height: 28px; min-width: 28px; padding: 0 6px; display: inline-flex; align-items: center; justify-content: center; gap: 4px; border-radius: var(--r-sm); color: var(--text-2); font-size: var(--fs-sm); }
.rb:hover:not(:disabled) { background: var(--bg-hover); color: var(--text); }
.rb.primary { flex: 1 0 100%; height: 30px; background: var(--accent); color: var(--text-on-accent); font-weight: 600; }
.rb.primary:hover { background: var(--accent-hover); color: var(--text-on-accent); }
.rb.danger:hover { color: var(--red); }
.rb:disabled { opacity: 0.4; cursor: not-allowed; }
.rail-list { list-style: none; margin: 0; padding: 8px; display: flex; flex-direction: column; gap: 8px; overflow-y: auto; flex: 1; }
.rail-item { position: relative; content-visibility: auto; contain-intrinsic-size: auto 100px; }
.rail-item.before::before, .rail-item.after::after { content: ''; position: absolute; left: 0; right: 0; height: 3px; border-radius: 2px; background: var(--accent); }
.rail-item.before::before { top: -5px; } .rail-item.after::after { bottom: -5px; }
.thumb { position: relative; display: block; width: 100%; padding: 0; border-radius: var(--r-md); text-align: left; }
.thumb:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 2px; }
.mini { display: block; pointer-events: none; border-radius: var(--r-sm); overflow: hidden; box-shadow: 0 0 0 1px var(--border-strong); transition: box-shadow var(--dur-fast, 120ms) ease-out; }
.thumb:hover .mini { box-shadow: 0 0 0 1px var(--text-3); }
.rail-item.on .mini, .rail-item.on .thumb:hover .mini { box-shadow: 0 0 0 2px var(--accent); }
.num { position: absolute; left: 4px; top: 3px; z-index: 2; font-family: var(--font-mono); font-size: var(--fs-xs); color: var(--text-2); background: var(--bg-elevated); padding: 0 4px; border-radius: var(--r-sm); }
.who { position: absolute; right: 4px; bottom: 4px; z-index: 2; display: flex; }
.dot { width: 18px; height: 18px; margin-left: -4px; border-radius: 50%; display: grid; place-items: center; font-size: 10px; font-weight: 700; color: #fff; box-shadow: 0 0 0 2px var(--bg-sidebar); }
.main { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
.bar { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; margin: 8px 16px 0; padding: 4px 8px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); box-shadow: var(--shadow-card); }
.tb { height: 30px; min-width: 30px; padding: 0 8px; display: inline-flex; align-items: center; justify-content: center; gap: 6px; border-radius: var(--r-sm); color: var(--text-2); font-size: var(--fs-sm); }
.tb:hover:not(:disabled) { background: var(--bg-hover); color: var(--text); }
.tb:disabled { opacity: 0.4; cursor: not-allowed; }
.tb:focus-visible, .rb:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 1px; }
.sep { width: 1px; height: 18px; background: var(--border); margin: 0 4px; }
.notice { margin: 8px 16px 0; padding: 8px 12px; border: 1px solid var(--border); border-radius: var(--r-md); font-size: var(--fs-sm); color: var(--text-2); background: var(--bg-card); }
.stagebox { position: relative; flex: 1; min-height: 0; display: flex; margin: 8px 16px 16px; padding: 24px; overflow: auto; border-radius: var(--r-md); background: var(--bg-column); box-shadow: inset 0 0 0 1px var(--border); }
.stagebox > .frame { margin: auto; flex: none; }
.spacer { flex: 1; }
.tb.on { background: var(--bg-selected); color: var(--accent-text); }
.tb.zoom { min-width: 44px; font-family: var(--font-mono); font-variant-numeric: tabular-nums; }
.grid-ov { position: absolute; inset: 0; pointer-events: none; z-index: 9990; background-image: linear-gradient(to right, color-mix(in srgb, var(--text) 18%, transparent) var(--lw), transparent var(--lw)), linear-gradient(to bottom, color-mix(in srgb, var(--text) 18%, transparent) var(--lw), transparent var(--lw)); }
.cbubble { position: absolute; z-index: 9997; display: inline-flex; align-items: center; gap: 3px; padding: 2px 7px; border-radius: 999px; background: var(--yellow); color: color-mix(in srgb, var(--yellow) 10%, black); font-size: 12px; font-weight: 700; transform: translate(-100%, -50%) scale(var(--k)); transform-origin: 100% 50%; box-shadow: var(--shadow-card); cursor: pointer; }
.cbubble.slide { transform: translate(0, 0) scale(var(--k)); transform-origin: 0 0; margin: 12px; }
.cbadge { position: absolute; right: 4px; top: 3px; z-index: 2; display: inline-flex; align-items: center; gap: 2px; padding: 0 5px; border-radius: 999px; background: var(--yellow); color: color-mix(in srgb, var(--yellow) 10%, black); font-size: 10px; font-weight: 700; }
.rail-sec { display: flex; align-items: center; gap: 2px; margin-top: 4px; }
.sec-toggle { flex: 1; min-width: 0; display: flex; align-items: center; gap: 4px; height: 24px; padding: 0 4px; border-radius: var(--r-sm); color: var(--text-2); font-family: var(--font-display); font-size: var(--fs-sm); font-weight: 600; text-align: left; }
.sec-toggle:hover, .sec-edit:hover { background: var(--bg-hover); color: var(--text); }
.sec-title { flex: 1; min-width: 0; }
.sec-n { font-family: var(--font-mono); font-size: var(--fs-xs); font-weight: 500; color: var(--text-3); }
.sec-edit { width: 22px; height: 22px; display: grid; place-items: center; border-radius: var(--r-sm); color: var(--text-3); }
.dot.more { background: var(--bg-active); color: var(--text-2); }
.peer-tag.editing { font-weight: 700; }
.empty { margin: auto; padding: 12px 16px; border: 1px dashed var(--border-strong); border-radius: var(--r-md); color: var(--text-2); font-size: var(--fs-md); }
.loading { position: absolute; inset: 0; display: grid; place-items: center; }
.frame { position: relative; box-shadow: 0 0 0 1px var(--border-strong), var(--shadow-md); touch-action: none; user-select: none; }
.ro .frame { touch-action: auto; }
.kb { position: absolute; left: 0; top: 0; margin: 0; padding: 0; list-style: none; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
.sr { position: absolute; left: 0; top: 0; margin: 0; padding: 0; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
.frame:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 3px; }
.kbring { position: absolute; outline: solid var(--border-focus); pointer-events: none; z-index: 9996; }
.sel { position: absolute; outline: solid var(--accent); pointer-events: none; }
.sel.thin { outline-color: var(--accent-text); opacity: 0.7; }
.sel.multi { outline-style: dashed; }
.handle { position: absolute; pointer-events: auto; background: var(--bg-elevated); border: 2px solid var(--accent); border-radius: 3px; box-sizing: border-box; touch-action: none; }
.handle.rot { border-radius: 50%; cursor: grab; background: var(--accent); }
.handle.conn { border-radius: 50%; background: var(--bg-elevated); border-color: var(--accent-text); }
.handle.conn:hover { background: var(--accent-soft); }
.conn-prev { position: absolute; left: 0; top: 0; pointer-events: none; overflow: visible; z-index: 9995; }
.conn-prev line { stroke: var(--accent); }
.sel.conn-target { outline-color: var(--accent); background: var(--accent-soft); }
.guide { position: absolute; background: var(--pal-pink); pointer-events: none; z-index: 9999; }
.marquee { position: absolute; outline: solid var(--accent); background: var(--accent-soft); pointer-events: none; }
.peer-box { position: absolute; outline-style: solid; pointer-events: none; }
.peer-tag { position: absolute; left: 0; top: 0; transform: translateY(-100%); padding: 1px 6px; border-radius: 3px; color: #fff; white-space: nowrap; }
.peer-cursor { position: absolute; width: 0; height: 0; pointer-events: none; z-index: 9998; transform: scale(var(--k)); transform-origin: 0 0; }
.peer-cursor::before { content: ''; position: absolute; left: 0; top: 0; width: 12px; height: 12px; background: var(--c); clip-path: polygon(0 0, 100% 45%, 45% 55%, 35% 100%); }
.peer-cursor span { position: absolute; left: 12px; top: 12px; padding: 1px 6px; border-radius: 3px; background: var(--c); color: #fff; font-size: 12px; white-space: nowrap; }
@media (max-width: 1100px) { .deck { grid-template-columns: 150px minmax(0, 1fr) 220px; } }
@media (prefers-reduced-motion: reduce) { .mini { transition: none; } }
@media (max-width: 720px) {
  .deck { grid-template-columns: 1fr; grid-template-rows: minmax(0, 1fr) auto; }
  .deck :deep(.ins) { display: none; }
  .main { order: 1; }
  .rail { order: 2; flex-direction: row; border-right: 0; border-top: 1px solid var(--border); }
  .rail-head { border-bottom: 0; flex-wrap: nowrap; }
  .rail-list { flex-direction: row; overflow-x: auto; overflow-y: hidden; }
  .rail-item { width: 120px; flex: none; }
}
</style>
