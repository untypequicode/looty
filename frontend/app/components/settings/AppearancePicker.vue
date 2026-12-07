<script setup lang="ts">
import { Check } from 'lucide-vue-next'
import { ref, watch } from 'vue'
import { useI18n } from '~/composables/useI18n'
import { ACCENTS, ACCENT_SWATCH, AVAILABLE_THEMES, type AccentId, type ThemeId } from '~/utils/appearance'
import { THEME_PREVIEW, type PreviewColours } from '~/utils/themePreview'

/** Variables CSS d'une moitié d'aperçu (couleurs du fichier de thème, pas du thème affiché). */
const vars = (c: PreviewColours) => ({ '--p-bg': c[0], '--p-side': c[1], '--p-card': c[2], '--p-text': c[3], '--p-accent': c[4] })

/**
 * Choix d'un thème et d'une couleur d'accent, avec une première option « par défaut »
 * (valeur `null`) qui hérite du niveau au-dessus : l'espace pour une personne, l'instance pour un espace.
 */
const props = defineProps<{
  theme: string | null
  accent: string | null
  /** Thème et accent hérités, montrés dans l'option par défaut. */
  inheritedTheme: ThemeId
  inheritedAccent: AccentId
  /** Libellé de l'option par défaut, avec {name} pour le thème ou la couleur hérités. */
  inheritLabel: string
  disabled?: boolean
}>()
const emit = defineEmits<{ 'update:theme': [string | null]; 'update:accent': [string | null] }>()
const { t } = useI18n()

// Choix affiché : suit les props (choix enregistré, y compris après rechargement) et bouge dès le clic, sans attendre le serveur.
const chosenTheme = ref<string | null>(props.theme ?? null)
const chosenAccent = ref<string | null>(props.accent ?? null)
watch(() => props.theme, (v) => { chosenTheme.value = v ?? null })
watch(() => props.accent, (v) => { chosenAccent.value = v ?? null })
function pickTheme(v: string | null) { chosenTheme.value = v; emit('update:theme', v) }
function pickAccent(v: string | null) { chosenAccent.value = v; emit('update:accent', v) }

const themeName = (id: string) => t(`appearance.themes.${id}`)
const accentName = (id: string) => t(`appearance.accents.${id}`)
const swatch = (id: string) => (id === 'theme' ? 'conic-gradient(from 45deg, var(--text-3) 0 50%, var(--bg-elevated) 0)' : ACCENT_SWATCH[id as keyof typeof ACCENT_SWATCH])
</script>

<template>
  <div class="picker">
    <div class="looks" role="radiogroup" :aria-label="t('appearance.themeTitle')">
      <button
        type="button" class="look" role="radio" :aria-checked="chosenTheme === null" :class="{ on: chosenTheme === null }" :disabled="disabled"
        @click="pickTheme(null)"
      >
        <span class="pv">
          <span v-for="m in (['light', 'dark'] as const)" :key="m" class="half" :style="vars(THEME_PREVIEW[inheritedTheme][m])"><b class="pv-side" /><b class="pv-card"><i class="pv-line" /><i class="pv-line short" /><i class="pv-acc" /></b></span>
        </span>
        <span class="name">{{ inheritLabel.replace('{name}', themeName(inheritedTheme)) }}</span>
      </button>
      <button
        v-for="id in AVAILABLE_THEMES" :key="id" type="button" class="look" role="radio" :aria-checked="chosenTheme === id" :class="{ on: chosenTheme === id }" :disabled="disabled"
        @click="pickTheme(id)"
      >
        <span class="pv">
          <span v-for="m in (['light', 'dark'] as const)" :key="m" class="half" :style="vars(THEME_PREVIEW[id][m])"><b class="pv-side" /><b class="pv-card"><i class="pv-line" /><i class="pv-line short" /><i class="pv-acc" /></b></span>
        </span>
        <span class="name">{{ themeName(id) }}</span>
      </button>
    </div>
    <div class="accents" role="radiogroup" :aria-label="t('appearance.accentTitle')">
      <button
        type="button" class="acc" role="radio" :aria-checked="chosenAccent === null" :class="{ on: chosenAccent === null }" :disabled="disabled"
        :title="inheritLabel.replace('{name}', accentName(inheritedAccent))" @click="pickAccent(null)"
      >
        <span class="dot" :style="{ background: swatch(inheritedAccent) }"><Check v-if="chosenAccent === null" :size="12" /></span>
        <span>{{ inheritLabel.replace('{name}', accentName(inheritedAccent)) }}</span>
      </button>
      <button
        v-for="id in ACCENTS" :key="id" type="button" class="acc" role="radio" :aria-checked="chosenAccent === id" :class="{ on: chosenAccent === id }" :disabled="disabled"
        @click="pickAccent(id)"
      >
        <span class="dot" :style="{ background: swatch(id) }"><Check v-if="chosenAccent === id" :size="12" /></span>
        <span>{{ accentName(id) }}</span>
      </button>
    </div>
  </div>
</template>

<style scoped>
.picker { display: grid; gap: 16px; }
.looks { display: grid; grid-template-columns: repeat(auto-fill, minmax(148px, 1fr)); gap: 10px; }
.look { display: block; border-radius: var(--r-md); padding: 6px 6px 8px; background: var(--bg-card); box-shadow: 0 0 0 1px var(--border); text-align: left; transition: box-shadow var(--dur-fast) var(--ease); }
.look:hover:not(:disabled):not(.on) { box-shadow: 0 0 0 1px var(--border-strong); }
.look.on { box-shadow: 0 0 0 2px var(--accent); }
.look:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.look:disabled { opacity: 0.6; cursor: default; }
/* Aperçu : la moitié claire puis la moitié sombre, chacune une mini-app (barre latérale, carte, texte, accent). */
.pv { display: grid; grid-template-columns: 1fr 1fr; height: 58px; border-radius: var(--r-sm); overflow: hidden; box-shadow: inset 0 0 0 1px var(--border); }
.half { display: grid; grid-template-columns: 22% 1fr; gap: 5px; padding: 0 6px 0 0; background: var(--p-bg); }
.pv-side { background: var(--p-side); }
.pv-card { align-self: center; display: grid; gap: 4px; padding: 6px; border-radius: 3px; background: var(--p-card); box-shadow: 0 0 0 1px color-mix(in srgb, var(--p-text) 12%, transparent); }
.pv-line { height: 3px; border-radius: 2px; background: var(--p-text); opacity: 0.85; }
.pv-line.short { width: 60%; opacity: 0.45; }
.pv-acc { width: 45%; height: 5px; border-radius: 2px; background: var(--p-accent); }
.name { display: block; margin-top: 8px; padding: 0 2px; font-weight: 500; font-size: var(--fs-sm); color: var(--text); }
.look:not(.on) .name { color: var(--text-2); }
.accents { display: flex; flex-wrap: wrap; gap: 6px; }
.acc { display: inline-flex; align-items: center; gap: 7px; height: 30px; padding: 0 10px 0 6px; border-radius: var(--r-full); box-shadow: 0 0 0 1px var(--border-strong); font-size: var(--fs-sm); color: var(--text-2); transition: box-shadow var(--dur-fast) var(--ease); }
.acc:hover:not(:disabled) { color: var(--text); }
.acc.on { box-shadow: 0 0 0 2px var(--accent); font-weight: 500; color: var(--text); }
.acc:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.acc:disabled { opacity: 0.6; cursor: default; }
.dot { width: 18px; height: 18px; border-radius: 50%; display: grid; place-items: center; color: var(--text-on-accent); box-shadow: inset 0 0 0 1px var(--border); }
</style>
