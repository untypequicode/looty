<script setup lang="ts">
import {
  AlignCenterHorizontal, AlignCenterVertical, AlignEndHorizontal, AlignEndVertical, AlignHorizontalSpaceBetween, AlignStartHorizontal, AlignStartVertical, AlignVerticalSpaceBetween,
  ArrowDownToLine, ArrowUpToLine, ChevronDown, ChevronUp, Copy, Group, Lock, LockOpen, Trash2, Ungroup,
  Crop, Replace, RotateCcw, Bold, Italic, Underline, Strikethrough, List, ListOrdered, AlignLeft, AlignCenter, AlignRight, Sigma,
} from 'lucide-vue-next'
import type { Editor } from '@tiptap/vue-3'
import { CODE_LANGUAGES } from '~/editor/codeLanguages'
import type { AlignMode } from '~/slides/geometry'
import type { ElementPatch, Slide, SlideElement, ZMove } from '~/slides/model'
import { useI18n } from '~/composables/useI18n'
import { FILTERS, FILTER_KEYS, IMAGE_MASKS, filterValue, isEdited, readImageEdit, resetProps, type FilterKey } from '~/slides/imageEdit'
import { FONTS, FONT_CATEGORIES, fontFamilyOf, slideFont } from '~/slides/fonts'
import { loadSlideFont, loadSlideFonts } from '~/slides/fontLoader'
import ColorField from './ColorField.vue'
import { THEMES, type ThemeChoice } from '~/slides/theme'

/**
 * Panneau de propriétés : sans sélection, l'arrière-plan de la diapositive ; avec une sélection,
 * remplissage, trait, texte, position, ordre, alignement, groupe. Lecture seule : rien n'est modifiable.
 */
const props = defineProps<{ slide: Slide; selected: SlideElement[]; canWrite: boolean; textEditor: Editor | null; theme: ThemeChoice }>()
const emit = defineEmits<{
  (e: 'patch', p: ElementPatch): void
  (e: 'patchImages', p: ElementPatch): void
  (e: 'background', v: string): void
  (e: 'theme', p: Partial<ThemeChoice>): void
  (e: 'z', m: ZMove): void
  (e: 'align', m: AlignMode): void
  (e: 'distribute', axis: 'x' | 'y'): void
  (e: 'group'): void
  (e: 'ungroup'): void
  (e: 'duplicate'): void
  (e: 'delete'): void
  (e: 'table', op: 'addRow' | 'addCol' | 'delRow' | 'delCol'): void
  (e: 'chart'): void
  (e: 'crop'): void
  (e: 'replace'): void
}>()
const { t } = useI18n()
const one = computed(() => (props.selected.length === 1 ? props.selected[0]! : null))
const first = computed(() => props.selected[0] ?? null)
const kinds = computed(() => new Set(props.selected.map((e) => e.type)))
const hasShape = computed(() => ['rect', 'ellipse', 'shape'].some((k) => kinds.value.has(k as 'rect')))
const hasText = computed(() => kinds.value.has('text'))
const hasLine = computed(() => kinds.value.has('line') || kinds.value.has('arrow') || kinds.value.has('connector'))
const hasArrow = computed(() => kinds.value.has('arrow') || kinds.value.has('connector'))
const conn = computed(() => (one.value?.type === 'connector' ? one.value : null))
const SIDES = ['top', 'right', 'bottom', 'left'] as const
const hasIcon = computed(() => kinds.value.has('icon'))
const hasChart = computed(() => kinds.value.has('chart'))
const hasTable = computed(() => kinds.value.has('table'))
const hasCode = computed(() => kinds.value.has('code'))
const hasMath = computed(() => kinds.value.has('math'))
const hasImage = computed(() => kinds.value.has('image'))
const edit = computed(() => readImageEdit(first.value?.props ?? {}))
const edited = computed(() => props.selected.some((e) => e.type === 'image' && isEdited(readImageEdit(e.props))))
function setFilter(k: FilterKey, e: Event) {
  emit('patchImages', { props: { [k]: filterValue(k, Number((e.target as HTMLInputElement).value)) } })
}
const grouped = computed(() => props.selected.some((e) => e.groupId))
const locked = computed(() => props.selected.length > 0 && props.selected.every((e) => e.locked))
const str = (k: string, d: string) => (typeof first.value?.props[k] === 'string' ? (first.value!.props[k] as string) : d)
const numProp = (k: string, d: number) => (typeof first.value?.props[k] === 'number' ? (first.value!.props[k] as number) : d)
const setProp = (k: string, v: string | number | boolean) => emit('patch', { props: { [k]: v } })
function setNum(k: 'x' | 'y' | 'w' | 'h' | 'rotation', e: Event) {
  const v = Number((e.target as HTMLInputElement).value)
  if (Number.isFinite(v)) emit('patch', { [k]: k === 'w' || k === 'h' ? Math.max(8, v) : v })
}
/** Police d'un texte : « Police du thème » retire la propriété (valeur vide), sinon l'identifiant choisi. */
function setFont(id: string) {
  if (id) void loadSlideFont(id)
  emit('patch', { props: { font: id ? slideFont(id)?.id : undefined } })
}
/** À l'ouverture de la liste, charge les polices pour que chaque choix s'affiche dans sa police. */
/** Police du thème de la présentation (#526) : celle que prend un texte sans police choisie ; sans thème, celle de l'application. */
const themeFont = computed(() => THEMES.find((th) => th.id === props.theme.id)?.font)
const loadAllFonts = () => void loadSlideFonts(FONTS.map((f) => f.id))
const fmt = (cmd: 'toggleBold' | 'toggleItalic' | 'toggleUnderline' | 'toggleStrike' | 'toggleBulletList' | 'toggleOrderedList') => (props.textEditor?.chain().focus() as any)?.[cmd]().run()
const active = (n: string) => !!props.textEditor?.isActive(n)
/** Insère une formule en ligne vide au curseur et ouvre son champ de saisie (#554). */
function insertFormula() {
  const ed = props.textEditor
  if (!ed) return
  ed.chain().focus().insertMathInline('').run()
  const at = ed.state.selection.from - 2
  if (ed.state.doc.nodeAt(at)?.type.name === 'mathInline') ed.commands.setNodeSelection(at)
}
const aligns = [['left', AlignLeft], ['center', AlignCenter], ['right', AlignRight]] as const
</script>

<template>
  <aside class="ins" data-slides-props :aria-label="t('slides.properties')">
    <template v-if="!selected.length">
      <h3>{{ t('slides.slide') }}</h3>
      <fieldset class="grp th" data-slides-theme>
        <legend>{{ t('slides.theme.title') }}</legend>
        <div class="th-mode" role="radiogroup" :aria-label="t('slides.theme.mode')">
          <button v-for="m in (['light', 'dark'] as const)" :key="m" type="button" role="radio" class="th-m" :class="{ on: theme.id !== null && theme.mode === m }" :aria-checked="theme.id !== null && theme.mode === m" :disabled="!canWrite || theme.id === null" :data-theme-mode="m" @click="emit('theme', { mode: m })">{{ t(`slides.theme.${m}`) }}</button>
        </div>
        <div class="th-list" role="radiogroup" :aria-label="t('slides.theme.title')">
          <button type="button" role="radio" class="th-b th-none" :class="{ on: theme.id === null }" :aria-checked="theme.id === null" :disabled="!canWrite" data-theme-id="none" @click="emit('theme', { id: null })">
            <span class="th-sw" aria-hidden="true">Aa</span>
            <span class="th-n">{{ t('slides.theme.none') }}</span>
          </button>
          <button v-for="th in THEMES" :key="th.id" type="button" role="radio" class="th-b" :class="{ on: theme.id === th.id }" :aria-checked="theme.id === th.id" :disabled="!canWrite" :data-theme-id="th.id" @click="emit('theme', { id: th.id })">
            <span class="th-sw" :style="{ background: th[theme.mode].bg, color: th[theme.mode].text, borderColor: th[theme.mode].line, fontFamily: th.fontDisplay, fontWeight: th.headingWeight, borderRadius: `${Math.min(th.radius, 10)}px` }" aria-hidden="true">Aa<i :style="{ background: th[theme.mode].accent }" /></span>
            <span class="th-n">{{ t(`slides.theme.names.${th.id}`) }}</span>
          </button>
        </div>
        <p class="hint">{{ t('slides.theme.hint') }}</p>
      </fieldset>
      <ColorField :label="t('slides.background')" :model-value="slide.background" :default-label="t('slides.defaultBackground')" @update:model-value="canWrite && emit('background', $event)" />
      <p class="hint">{{ canWrite ? t('slides.selectHint') : t('slides.readOnly') }}</p>
    </template>
    <template v-else>
      <h3>{{ selected.length > 1 ? t('slides.nSelected', { count: selected.length }) : t(`slides.types.${one!.type}`) }}</h3>
      <div v-if="canWrite" class="row">
        <button type="button" class="ib" :title="t('slides.duplicate')" :aria-label="t('slides.duplicate')" @click="emit('duplicate')"><Copy :size="15" /></button>
        <button type="button" class="ib" :title="locked ? t('slides.unlock') : t('slides.lock')" :aria-label="locked ? t('slides.unlock') : t('slides.lock')" :aria-pressed="locked" :class="{ on: locked }" @click="emit('patch', { locked: !locked })"><component :is="locked ? Lock : LockOpen" :size="15" /></button>
        <button v-if="selected.length > 1" type="button" class="ib" :title="t('slides.group')" :aria-label="t('slides.group')" @click="emit('group')"><Group :size="15" /></button>
        <button v-if="grouped" type="button" class="ib" :title="t('slides.ungroup')" :aria-label="t('slides.ungroup')" @click="emit('ungroup')"><Ungroup :size="15" /></button>
        <button type="button" class="ib danger" :title="t('slides.delete')" :aria-label="t('slides.delete')" @click="emit('delete')"><Trash2 :size="15" /></button>
      </div>

      <fieldset v-if="canWrite && hasText" class="grp">
        <legend>{{ t('slides.text') }}</legend>
        <div class="row">
          <button type="button" class="ib" :class="{ on: active('bold') }" :disabled="!textEditor" :title="t('editor.bold')" :aria-label="t('editor.bold')" @mousedown.prevent @click="fmt('toggleBold')"><Bold :size="15" /></button>
          <button type="button" class="ib" :class="{ on: active('italic') }" :disabled="!textEditor" :title="t('editor.italic')" :aria-label="t('editor.italic')" @mousedown.prevent @click="fmt('toggleItalic')"><Italic :size="15" /></button>
          <button type="button" class="ib" :class="{ on: active('underline') }" :disabled="!textEditor" :title="t('editor.underline')" :aria-label="t('editor.underline')" @mousedown.prevent @click="fmt('toggleUnderline')"><Underline :size="15" /></button>
          <button type="button" class="ib" :class="{ on: active('strike') }" :disabled="!textEditor" :title="t('editor.strike')" :aria-label="t('editor.strike')" @mousedown.prevent @click="fmt('toggleStrike')"><Strikethrough :size="15" /></button>
          <button type="button" class="ib" :class="{ on: active('bulletList') }" :disabled="!textEditor" :title="t('slides.bulletList')" :aria-label="t('slides.bulletList')" @mousedown.prevent @click="fmt('toggleBulletList')"><List :size="15" /></button>
          <button type="button" class="ib" :class="{ on: active('orderedList') }" :disabled="!textEditor" :title="t('slides.orderedList')" :aria-label="t('slides.orderedList')" @mousedown.prevent @click="fmt('toggleOrderedList')"><ListOrdered :size="15" /></button>
          <button type="button" class="ib" :class="{ on: active('mathInline') }" :disabled="!textEditor" :title="t('slides.formula')" :aria-label="t('slides.formula')" data-insert-formula @mousedown.prevent @click="insertFormula"><Sigma :size="15" /></button>
        </div>
        <div class="row">
          <button v-for="[a, icon] in aligns" :key="a" type="button" class="ib" :class="{ on: str('align', 'left') === a }" :title="t(`slides.textAlign.${a}`)" :aria-label="t(`slides.textAlign.${a}`)" :aria-pressed="str('align', 'left') === a" @click="setProp('align', a)"><component :is="icon" :size="15" /></button>
          <label class="num sm"><span>{{ t('slides.fontSize') }}</span><input type="number" min="8" max="400" step="2" :value="numProp('fontSize', 48)" @change="setProp('fontSize', Math.min(400, Math.max(8, Number(($event.target as HTMLInputElement).value) || 48)))" /></label>
        </div>
        <label class="num" data-font-picker>
          <span>{{ t('slides.font') }}</span>
          <select :value="slideFont(str('font', ''))?.id ?? ''" :style="{ fontFamily: fontFamilyOf(str('font', '')) ?? themeFont }" @focus="loadAllFonts" @change="setFont(($event.target as HTMLSelectElement).value)">
            <option value="" :style="{ fontFamily: themeFont }">{{ t('slides.fontTheme') }}</option>
            <optgroup v-for="c in FONT_CATEGORIES" :key="c" :label="t(`slides.fontGroups.${c}`)">
              <option v-for="f in FONTS.filter((x) => x.category === c)" :key="f.id" :value="f.id" :style="{ fontFamily: f.stack }">{{ f.name }}</option>
            </optgroup>
          </select>
        </label>
        <ColorField :label="t('slides.textColor')" :model-value="str('color', 'default')" @update:model-value="setProp('color', $event)" />
      </fieldset>

      <fieldset v-if="canWrite && hasShape" class="grp">
        <legend>{{ t('slides.shape') }}</legend>
        <ColorField :label="t('slides.fill')" :model-value="str('fill', 'none')" allow-none @update:model-value="setProp('fill', $event)" />
        <ColorField :label="t('slides.stroke')" :model-value="str('stroke', 'none')" allow-none @update:model-value="setProp('stroke', $event)" />
        <label class="num"><span>{{ t('slides.strokeWidth') }}</span><input type="number" min="0" max="60" :value="numProp('strokeWidth', 0)" @change="setProp('strokeWidth', Math.min(60, Math.max(0, Number(($event.target as HTMLInputElement).value) || 0)))" /></label>
      </fieldset>

      <fieldset v-if="canWrite && hasLine" class="grp">
        <legend>{{ t(kinds.has('connector') ? 'slides.types.connector' : hasArrow ? 'slides.types.arrow' : 'slides.types.line') }}</legend>
        <ColorField :label="t('slides.stroke')" :model-value="str('stroke', 'default')" @update:model-value="setProp('stroke', $event)" />
        <label class="num"><span>{{ t('slides.strokeWidth') }}</span><input type="number" min="1" max="60" :value="numProp('strokeWidth', 6)" @change="setProp('strokeWidth', Math.min(60, Math.max(1, Number(($event.target as HTMLInputElement).value) || 6)))" /></label>
      </fieldset>

      <fieldset v-if="canWrite && hasArrow" class="grp">
        <legend>{{ t('slides.collab.heads') }}</legend>
        <div class="row">
          <button v-for="h in ['none', 'end', 'both']" :key="h" type="button" class="ib wide" :class="{ on: str('head', 'end') === h }" :aria-pressed="str('head', 'end') === h" :data-head="h" @click="setProp('head', h)">{{ t(`slides.collab.head.${h}`) }}</button>
        </div>
      </fieldset>

      <fieldset v-if="canWrite && conn" class="grp" data-connector-props>
        <legend>{{ t('slides.connector.route') }}</legend>
        <div class="row">
          <button v-for="r in ['straight', 'elbow']" :key="r" type="button" class="ib wide" :class="{ on: str('route', 'straight') === r }" :aria-pressed="str('route', 'straight') === r" :data-route="r" @click="setProp('route', r)">{{ t(`slides.connector.${r}`) }}</button>
        </div>
        <div v-for="end in (['from', 'to'] as const)" :key="end" class="row end">
          <label class="num"><span>{{ t(`slides.connector.${end}`) }}</span>
            <select v-if="str(end, '')" :data-connector-side="end" :value="str(`${end}Side`, 'right')" @change="setProp(`${end}Side`, ($event.target as HTMLSelectElement).value)"><option v-for="s in SIDES" :key="s" :value="s">{{ t(`slides.connector.side.${s}`) }}</option></select>
            <span v-else class="free" :data-connector-free="end">{{ t('slides.connector.free') }}</span>
          </label>
          <button v-if="str(end, '')" type="button" class="ib wide" :data-connector-detach="end" @click="emit('patch', { props: { [end]: undefined } })">{{ t('slides.connector.detach') }}</button>
        </div>
      </fieldset>

      <fieldset v-if="canWrite && hasIcon" class="grp">
        <legend>{{ t('slides.types.icon') }}</legend>
        <ColorField :label="t('slides.textColor')" :model-value="str('color', 'default')" @update:model-value="setProp('color', $event)" />
        <label class="num"><span>{{ t('slides.strokeWidth') }}</span><input type="number" min="0.5" max="6" step="0.5" :value="numProp('strokeWidth', 2)" @change="setProp('strokeWidth', Math.min(6, Math.max(0.5, Number(($event.target as HTMLInputElement).value) || 2)))" /></label>
      </fieldset>

      <fieldset v-if="canWrite && hasChart && one" class="grp" data-chart-props>
        <legend>{{ t('slides.types.chart') }}</legend>
        <button type="button" class="ib wide" data-chart-edit @click="emit('chart')">{{ t('slides.chart.edit') }}</button>
      </fieldset>

      <fieldset v-if="canWrite && hasTable" class="grp" data-table-props>
        <legend>{{ t('slides.types.table') }}</legend>
        <div v-if="one" class="row">
          <button type="button" class="ib wide" data-table-op="addRow" @click="emit('table', 'addRow')">{{ t('slides.blocks.addRow') }}</button>
          <button type="button" class="ib wide" data-table-op="addCol" @click="emit('table', 'addCol')">{{ t('slides.blocks.addCol') }}</button>
        </div>
        <div v-if="one" class="row">
          <button type="button" class="ib wide" data-table-op="delRow" @click="emit('table', 'delRow')">{{ t('slides.blocks.delRow') }}</button>
          <button type="button" class="ib wide" data-table-op="delCol" @click="emit('table', 'delCol')">{{ t('slides.blocks.delCol') }}</button>
        </div>
        <label class="chk"><input type="checkbox" :checked="first?.props.header !== false" @change="setProp('header', ($event.target as HTMLInputElement).checked)" /> <span>{{ t('slides.blocks.header') }}</span></label>
        <label class="num"><span>{{ t('slides.fontSize') }}</span><input type="number" min="8" max="200" step="2" :value="numProp('fontSize', 32)" @change="setProp('fontSize', Math.min(200, Math.max(8, Number(($event.target as HTMLInputElement).value) || 32)))" /></label>
        <ColorField :label="t('slides.textColor')" :model-value="str('color', 'default')" @update:model-value="setProp('color', $event)" />
      </fieldset>

      <fieldset v-if="canWrite && hasCode" class="grp">
        <legend>{{ t('slides.types.code') }}</legend>
        <label class="num"><span>{{ t('slides.blocks.language') }}</span>
          <select data-code-language :value="str('language', 'plaintext')" @change="setProp('language', ($event.target as HTMLSelectElement).value)"><option v-for="l in CODE_LANGUAGES" :key="l" :value="l">{{ l }}</option></select>
        </label>
        <label class="num"><span>{{ t('slides.fontSize') }}</span><input type="number" min="8" max="200" step="2" :value="numProp('fontSize', 28)" @change="setProp('fontSize', Math.min(200, Math.max(8, Number(($event.target as HTMLInputElement).value) || 28)))" /></label>
      </fieldset>

      <fieldset v-if="canWrite && hasMath" class="grp">
        <legend>{{ t('slides.types.math') }}</legend>
        <label class="num"><span>{{ t('slides.fontSize') }}</span><input type="number" min="8" max="400" step="2" :value="numProp('fontSize', 56)" @change="setProp('fontSize', Math.min(400, Math.max(8, Number(($event.target as HTMLInputElement).value) || 56)))" /></label>
        <ColorField :label="t('slides.textColor')" :model-value="str('color', 'default')" @update:model-value="setProp('color', $event)" />
      </fieldset>

      <fieldset v-if="canWrite && hasImage" class="grp" data-image-props>
        <legend>{{ t('slides.types.image') }}</legend>
        <div v-if="one" class="row">
          <button type="button" class="ib wide" data-image-crop-start :disabled="one.locked" @click="emit('crop')"><Crop :size="14" /> {{ t('slides.imageEdit.crop') }}</button>
          <button type="button" class="ib wide" data-image-replace :disabled="one.locked" @click="emit('replace')"><Replace :size="14" /> {{ t('slides.imageEdit.replace') }}</button>
        </div>
        <div class="row" role="group" :aria-label="t('slides.imageEdit.mask')">
          <button v-for="m in IMAGE_MASKS" :key="m" type="button" class="ib wide" :class="{ on: edit.mask === m }" :aria-pressed="edit.mask === m" :data-image-mask="m" @click="emit('patchImages', { props: { mask: m === 'none' ? undefined : m } })">{{ t(`slides.imageEdit.masks.${m}`) }}</button>
        </div>
        <label v-for="k in FILTER_KEYS" :key="k" class="rng">
          <span class="lbl">{{ t(`slides.imageEdit.filters.${k}`) }}<output>{{ edit.filters[k] }}{{ k === 'fBlur' ? '' : '%' }}</output></span>
          <input type="range" :min="FILTERS[k].min" :max="FILTERS[k].max" :step="FILTERS[k].step" :value="edit.filters[k]" :data-image-filter="k" @change="setFilter(k, $event)" />
        </label>
        <button v-if="edited" type="button" class="ib wide reset" data-image-reset @click="emit('patchImages', { props: resetProps() })"><RotateCcw :size="14" /> {{ t('slides.imageEdit.reset') }}</button>
        <p class="hint">{{ t('slides.imageEdit.nonDestructive') }}</p>
      </fieldset>

      <fieldset v-if="one && one.type !== 'connector'" class="grp">
        <legend>{{ t('slides.position') }}</legend>
        <div class="grid2">
          <label class="num"><span>X</span><input type="number" :value="Math.round(one.x)" :disabled="!canWrite" @change="setNum('x', $event)" /></label>
          <label class="num"><span>Y</span><input type="number" :value="Math.round(one.y)" :disabled="!canWrite" @change="setNum('y', $event)" /></label>
          <label class="num"><span>{{ t('slides.width') }}</span><input type="number" :value="Math.round(one.w)" :disabled="!canWrite" @change="setNum('w', $event)" /></label>
          <label class="num"><span>{{ t('slides.height') }}</span><input type="number" :value="Math.round(one.h)" :disabled="!canWrite" @change="setNum('h', $event)" /></label>
          <label class="num"><span>{{ t('slides.rotation') }}</span><input type="number" :value="Math.round(one.rotation)" :disabled="!canWrite" @change="setNum('rotation', $event)" /></label>
        </div>
      </fieldset>

      <fieldset v-if="canWrite" class="grp">
        <legend>{{ t('slides.arrange') }}</legend>
        <div class="row">
          <button type="button" class="ib" :title="t('slides.toFront')" :aria-label="t('slides.toFront')" @click="emit('z', 'front')"><ArrowUpToLine :size="15" /></button>
          <button type="button" class="ib" :title="t('slides.forward')" :aria-label="t('slides.forward')" @click="emit('z', 'forward')"><ChevronUp :size="15" /></button>
          <button type="button" class="ib" :title="t('slides.backward')" :aria-label="t('slides.backward')" @click="emit('z', 'backward')"><ChevronDown :size="15" /></button>
          <button type="button" class="ib" :title="t('slides.toBack')" :aria-label="t('slides.toBack')" @click="emit('z', 'back')"><ArrowDownToLine :size="15" /></button>
        </div>
        <div class="row">
          <button type="button" class="ib" :title="t('slides.alignLeft')" :aria-label="t('slides.alignLeft')" @click="emit('align', 'left')"><AlignStartVertical :size="15" /></button>
          <button type="button" class="ib" :title="t('slides.alignCenter')" :aria-label="t('slides.alignCenter')" @click="emit('align', 'center')"><AlignCenterVertical :size="15" /></button>
          <button type="button" class="ib" :title="t('slides.alignRight')" :aria-label="t('slides.alignRight')" @click="emit('align', 'right')"><AlignEndVertical :size="15" /></button>
          <button type="button" class="ib" :title="t('slides.alignTop')" :aria-label="t('slides.alignTop')" @click="emit('align', 'top')"><AlignStartHorizontal :size="15" /></button>
          <button type="button" class="ib" :title="t('slides.alignMiddle')" :aria-label="t('slides.alignMiddle')" @click="emit('align', 'middle')"><AlignCenterHorizontal :size="15" /></button>
          <button type="button" class="ib" :title="t('slides.alignBottom')" :aria-label="t('slides.alignBottom')" @click="emit('align', 'bottom')"><AlignEndHorizontal :size="15" /></button>
        </div>
        <div v-if="selected.length > 2" class="row">
          <button type="button" class="ib" :title="t('slides.distributeH')" :aria-label="t('slides.distributeH')" @click="emit('distribute', 'x')"><AlignHorizontalSpaceBetween :size="15" /></button>
          <button type="button" class="ib" :title="t('slides.distributeV')" :aria-label="t('slides.distributeV')" @click="emit('distribute', 'y')"><AlignVerticalSpaceBetween :size="15" /></button>
        </div>
      </fieldset>

      <label v-if="one && canWrite" class="alt"><span>{{ t('slides.altText') }}</span><input type="text" maxlength="300" :value="one.alt" :placeholder="t('slides.altHint')" @change="emit('patch', { alt: ($event.target as HTMLInputElement).value })" /></label>
    </template>
    <slot />
  </aside>
</template>

<style scoped>
.ins { display: flex; flex-direction: column; gap: 16px; padding: 16px; overflow-y: auto; background: var(--bg-panel); border-left: 1px solid var(--border); min-width: 0; }
h3 { margin: 0; font-family: var(--font-display); font-size: 16px; font-weight: 600; }
.hint { margin: 0; color: var(--text-3); font-size: var(--fs-sm); }
.grp { border: 0; border-top: 1px solid var(--border); margin: 0; padding: 12px 0 0; display: flex; flex-direction: column; gap: 8px; min-width: 0; }
.th-mode { display: grid; grid-template-columns: 1fr 1fr; gap: 2px; padding: 2px; border-radius: var(--r-sm); background: var(--bg-input); border: 1px solid var(--border); }
.th-m { height: 26px; border-radius: var(--r-xs); font-size: var(--fs-sm); color: var(--text-2); }
.th-m:hover:not(:disabled) { background: var(--bg-hover); color: var(--text); }
.th-m.on { background: var(--bg-selected); color: var(--accent-text); font-weight: 500; }
.th-list { display: grid; grid-template-columns: repeat(2, 1fr); gap: 6px; }
.th-b { display: flex; flex-direction: column; gap: 4px; padding: 5px; border-radius: var(--r-sm); border: 1px solid var(--border); text-align: left; color: var(--text); }
.th-b:hover:not(:disabled) { background: var(--bg-hover); }
.th-b.on { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
.th-none { grid-column: 1 / -1; }
.th-sw { position: relative; display: grid; place-items: center; height: 38px; border: 1px solid; font-size: 18px; line-height: 1; }
.th-sw i { position: absolute; right: 6px; bottom: 6px; width: 8px; height: 8px; border-radius: 50%; }
.th-n { font-size: var(--fs-sm); padding: 0 2px; }
.th-m:focus-visible, .th-b:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 1px; }
.grp > legend { padding: 0 8px 0 0; font-family: var(--font-display); font-size: var(--fs-sm); font-weight: 600; color: var(--text-2); }
.row { display: flex; flex-wrap: wrap; gap: 4px; align-items: center; }
.ib { width: 30px; height: 30px; display: grid; place-items: center; border-radius: var(--r-sm); color: var(--text-2); }
.ib:hover:not(:disabled) { background: var(--bg-hover); color: var(--text); }
.ib.wide { width: auto; padding: 0 8px; font-size: var(--fs-sm); }
.ib.on { background: var(--bg-selected); color: var(--accent-text); }
.ib.danger:hover { color: var(--red); }
.ib:disabled { opacity: 0.4; cursor: not-allowed; }
.ib:focus-visible, input:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 1px; }
.grid2 { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
.num { display: flex; align-items: center; gap: 6px; font-size: var(--fs-sm); color: var(--text-2); }
.num.sm { margin-left: auto; }
.num select { flex: 1; min-width: 0; height: 28px; font-size: var(--fs-sm); padding: 0 6px; border-radius: var(--r-sm); background: var(--bg-input); border: 1px solid var(--border); color: var(--text); }
.chk { display: flex; align-items: center; gap: 6px; font-size: var(--fs-sm); color: var(--text-2); }
.num input:hover { border-color: var(--border-strong); }
.num input { width: 100%; min-width: 0; height: 28px; font-family: var(--font-mono); font-size: var(--fs-sm); padding: 0 6px; border-radius: var(--r-sm); background: var(--bg-input); border: 1px solid var(--border); color: var(--text); }
.num.sm input { width: 56px; }
.ib.wide { gap: 4px; }
.rng { display: flex; flex-direction: column; gap: 2px; font-size: var(--fs-sm); color: var(--text-2); }
.rng .lbl { display: flex; justify-content: space-between; }
.rng output { font-family: var(--font-mono); color: var(--text); }
.rng input[type='range'] { width: 100%; accent-color: var(--accent); }
.rng input[type='range']:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 2px; }
.row.end { flex-wrap: nowrap; justify-content: space-between; }
.row.end .num { flex: 1; min-width: 0; }
.free { color: var(--text-2); }
.alt { display: flex; flex-direction: column; gap: 4px; font-size: var(--fs-sm); color: var(--text-2); }
.alt input { height: 30px; padding: 0 8px; border-radius: var(--r-sm); background: var(--bg-input); border: 1px solid var(--border); color: var(--text); }
@media (pointer: coarse) { .ib { width: 40px; height: 40px; } .num input { height: 36px; } }
</style>
