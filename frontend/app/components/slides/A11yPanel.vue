<script setup lang="ts">
import type * as Y from 'yjs'
import { useDebounceFn } from '@vueuse/core'
import { CircleAlert, TriangleAlert } from 'lucide-vue-next'
import { checkDeck, type A11yWarning } from '~/slides/a11yCheck'
import { updateElement, type Slide } from '~/slides/model'
import { readTheme, themeVars } from '~/slides/theme'
import { useI18n } from '~/composables/useI18n'
import { useTheme } from '~/composables/useTheme'
import { useUserPrefs } from '~/composables/usePrefs'

/**
 * Vérification de l'accessibilité et de la lisibilité (issue #306), dans le panneau de propriétés :
 * avertissements groupés par diapositive, jamais bloquants. Choisir un avertissement ouvre la
 * diapositive et sélectionne l'élément ; le texte alternatif d'une image se corrige sur place.
 * Désactivable par personne (préférence `slidesCheck`, synchronisée entre appareils). Règles locales
 * dans `~/slides/a11yCheck` ; les couleurs de thème sont résolues ici, depuis les styles calculés.
 */
const props = defineProps<{ doc: Y.Doc; slides: Slide[]; tick: number; canWrite: boolean; selectedId: string | null }>()
const emit = defineEmits<{ (e: 'select', slideId: string, elementId: string): void }>()
const { t } = useI18n()
const { prefs, update } = useUserPrefs()
const enabled = computed(() => prefs.value.slidesCheck !== false)
const { mode, look, accent } = useTheme()

const probe = ref<HTMLElement | null>(null)
// Les couleurs de thème se résolvent avec les jetons du thème de la présentation, pas ceux de l'application.
const probeStyle = computed(() => { void props.tick; const th = readTheme(props.doc); return themeVars(th.id, th.mode) })
function resolver() {
  const cache = new Map<string, string | null>()
  return (css: string): string | null => {
    if (cache.has(css)) return cache.get(css)!
    let out: string | null = null
    const el = probe.value
    if (el) {
      el.style.color = ''
      el.style.color = css
      if (el.style.color) out = getComputedStyle(el).color
      el.style.color = ''
    }
    cache.set(css, out)
    return out
  }
}

const warnings = shallowRef<A11yWarning[]>([])
function run() {
  warnings.value = enabled.value ? checkDeck(props.doc, props.slides, { resolve: resolver() }) : []
}
const runSoon = useDebounceFn(run, 300)
onMounted(run)
watch(() => props.tick, () => { if (enabled.value) void runSoon() })
watch(enabled, run)
// Le thème change les couleurs résolues : on revérifie une fois ses variables appliquées.
watch([mode, look, accent], () => nextTick(run))

interface Group { slide: Slide; n: number; items: A11yWarning[] }
const groups = computed<Group[]>(() => {
  const by = new Map<string, A11yWarning[]>()
  for (const w of warnings.value) by.set(w.slideId, [...(by.get(w.slideId) ?? []), w])
  return props.slides.flatMap((slide, i) => (by.has(slide.id) ? [{ slide, n: i + 1, items: by.get(slide.id)! }] : []))
})
const count = computed(() => warnings.value.length)
const countLabel = computed(() => t('slides.a11y.count', { count: count.value }))

const message = (w: A11yWarning) => t(w.rule === 'tooLong' && !w.elementId ? 'slides.a11y.rules.tooLongSlide' : `slides.a11y.rules.${w.rule}`, w.params)
const typeOf = (w: A11yWarning) => {
  const e = props.slides.find((s) => s.id === w.slideId)?.elements.find((x) => x.id === w.elementId)
  return e ? t(`slides.types.${e.type}`) : t('slides.a11y.slideWide')
}
const key = (w: A11yWarning) => `${w.slideId}:${w.elementId}:${w.rule}`
const draft = reactive<Record<string, string>>({})
function saveAlt(w: A11yWarning) {
  const v = (draft[key(w)] ?? '').trim()
  if (!props.canWrite || !v) return
  updateElement(props.doc, w.slideId, w.elementId, { alt: v })
  delete draft[key(w)]
  run()
}
</script>

<template>
  <section class="a11y" data-a11y-panel :aria-label="t('slides.a11y.panel')">
    <span ref="probe" class="probe" :style="probeStyle" aria-hidden="true" />
    <div class="head">
      <h3>{{ t('slides.a11y.title') }}</h3>
      <span v-if="enabled" class="badge" data-a11y-count :class="{ zero: !count }" role="status" :aria-label="countLabel">{{ count }}</span>
    </div>
    <label class="chk"><input type="checkbox" data-a11y-toggle :checked="enabled" @change="update({ slidesCheck: ($event.target as HTMLInputElement).checked })" /> <span>{{ t('slides.a11y.enable') }}</span></label>
    <p v-if="!enabled" class="hint">{{ t('slides.a11y.off') }}</p>
    <p v-else-if="!count" class="hint" data-a11y-none>{{ t('slides.a11y.none') }}</p>
    <template v-else>
      <p class="hint">{{ t('slides.a11y.hint') }}</p>
      <section v-for="g in groups" :key="g.slide.id" class="grp" :aria-label="t('slides.slideN', { n: g.n })">
        <h4>{{ t('slides.slideN', { n: g.n }) }}</h4>
        <ul>
          <li v-for="w in g.items" :key="key(w)" data-a11y-warning :data-rule="w.rule" :class="{ cur: !!w.elementId && w.elementId === selectedId }">
            <button type="button" class="go" @click="emit('select', w.slideId, w.elementId)">
              <component :is="w.severity === 'error' ? CircleAlert : TriangleAlert" :size="15" :class="w.severity" aria-hidden="true" />
              <span><b>{{ typeOf(w) }}.</b> {{ message(w) }}</span>
            </button>
            <form v-if="(w.rule === 'imageAlt' || w.rule === 'embedTitle' || w.rule === 'chartTitle') && canWrite" class="fix" @submit.prevent="saveAlt(w)">
              <input v-model="draft[key(w)]" type="text" maxlength="300" data-a11y-alt :aria-label="t('slides.a11y.altLabel')" :placeholder="t('slides.altHint')" />
              <button type="submit" class="save" :disabled="!(draft[key(w)] ?? '').trim()">{{ t('slides.a11y.altSave') }}</button>
            </form>
          </li>
        </ul>
      </section>
    </template>
  </section>
</template>

<style scoped>
.a11y { display: flex; flex-direction: column; gap: 10px; padding-top: 16px; border-top: 1px solid var(--border); position: relative; }
.probe { position: absolute; width: 0; height: 0; overflow: hidden; visibility: hidden; }
.head { display: flex; align-items: center; gap: 8px; }
h3 { margin: 0; font-family: var(--font-display); font-size: 16px; font-weight: 600; }
h4 { margin: 0; font-size: var(--fs-sm); font-weight: 600; color: var(--text-2); }
.badge { min-width: 22px; height: 22px; padding: 0 7px; box-sizing: border-box; display: inline-grid; place-items: center; border-radius: 11px; background: var(--accent-soft); color: var(--accent-text); font-size: var(--fs-sm); font-weight: 600; }
.badge.zero { background: var(--bg-hover); color: var(--text-2); }
.hint { margin: 0; color: var(--text-2); font-size: var(--fs-xs); }
.chk { display: flex; align-items: center; gap: 6px; font-size: var(--fs-sm); color: var(--text-2); }
.grp { display: flex; flex-direction: column; gap: 6px; }
ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
li { border-radius: var(--r-sm); border: 1px solid var(--border); }
li.cur { border-color: var(--accent); background: var(--bg-selected); }
.go { display: flex; gap: 8px; align-items: flex-start; width: 100%; padding: 8px; text-align: left; color: var(--text); font-size: var(--fs-sm); border-radius: var(--r-sm); }
.go:hover { background: var(--bg-hover); }
.go svg { flex: none; margin-top: 2px; }
.go .error { color: var(--red); }
.go .warning { color: var(--orange); }
.go span { min-width: 0; overflow-wrap: anywhere; }
.fix { display: flex; gap: 4px; padding: 0 8px 8px; }
.fix input { flex: 1; min-width: 0; height: 28px; padding: 0 8px; border-radius: var(--r-sm); background: var(--bg-input); border: 1px solid var(--border); color: var(--text); font-size: var(--fs-sm); }
.save { height: 28px; padding: 0 10px; border-radius: var(--r-sm); border: 1px solid var(--border); color: var(--text); font-size: var(--fs-sm); }
.save:hover:not(:disabled) { background: var(--bg-hover); }
.save:disabled { opacity: 0.5; cursor: not-allowed; }
button:focus-visible, input:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 1px; }
</style>
