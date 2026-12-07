<script setup lang="ts">
import { Check } from 'lucide-vue-next'
import { useI18n } from '~/composables/useI18n'
import { ACCENTS, ACCENT_SWATCH, AVAILABLE_THEMES, type AccentId, type ThemeId } from '~/utils/appearance'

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

/** Aperçu de chaque thème : fond, surface, texte et accent (valeurs du mode sombre et clair). */
const PREVIEW: Record<string, { dark: string[]; light: string[] }> = {
  nocturne: { dark: ['#0c0d10', '#15161b', '#edeef2', '#4b4fe3'], light: ['#fbfbfc', '#ffffff', '#16171c', '#4b4fe3'] },
  sumi: { dark: ['#161614', '#1d1c1a', '#eceae4', '#f06a4f'], light: ['#f8f8f5', '#ffffff', '#23221f', '#c0391f'] },
  grille: { dark: ['#0c0c0c', '#141414', '#ededed', '#ff5a1f'], light: ['#ffffff', '#f2f2f2', '#111111', '#ff5a1f'] },
  metro: { dark: ['#0e1729', '#15213a', '#eef1f5', '#f5a524'], light: ['#f3f5f8', '#ffffff', '#0e1729', '#2f6ae8'] },
  cocon: { dark: ['#191817', '#232220', '#eeece8', '#3dd47a'], light: ['#eeedea', '#ffffff', '#1f1e1c', '#0f7f45'] },
  riso: { dark: ['#10131b', '#1e3577', '#eef0ea', '#ff4fa3'], light: ['#f4f5f0', '#2b4c9b', '#18213e', '#ff3f98'] },
  surligneur: { dark: ['#151618', '#1c1d20', '#e8e8e4', '#f1e35c'], light: ['#fbfbfd', '#ffffff', '#1b1d21', '#ffe000'] },
  departs: { dark: ['#0e0f11', '#1f2024', '#edede8', '#ffb21e'], light: ['#ecece8', '#1a1b1e', '#141518', '#ffb21e'] },
  tampon: { dark: ['#0a1020', '#141d33', '#e6eaf4', '#ff5c63'], light: ['#f5f6fa', '#ffffff', '#0f1a33', '#d2252c'] },
  graphite: { dark: ['#0e0e10', '#18181b', '#ededef', '#2563eb'], light: ['#ffffff', '#f7f7f8', '#18181b', '#2563eb'] },
}
const themeName = (id: string) => t(`appearance.themes.${id}`)
const accentName = (id: string) => t(`appearance.accents.${id}`)
const swatch = (id: string) => (id === 'theme' ? 'conic-gradient(from 45deg, var(--text-3) 0 50%, var(--bg-elevated) 0)' : ACCENT_SWATCH[id as keyof typeof ACCENT_SWATCH])
</script>

<template>
  <div class="picker">
    <div class="looks" role="radiogroup" :aria-label="t('appearance.themeTitle')">
      <button
        type="button" class="look" role="radio" :aria-checked="theme === null" :class="{ on: theme === null }" :disabled="disabled"
        @click="emit('update:theme', null)"
      >
        <span class="pv inherit"><span /><span /><span /></span>
        <span class="name">{{ inheritLabel.replace('{name}', themeName(inheritedTheme)) }}</span>
      </button>
      <button
        v-for="id in AVAILABLE_THEMES" :key="id" type="button" class="look" role="radio" :aria-checked="theme === id" :class="{ on: theme === id }" :disabled="disabled"
        @click="emit('update:theme', id)"
      >
        <span class="pv">
          <span class="half" :style="{ background: PREVIEW[id]?.light[0] }"><i :style="{ '--s': PREVIEW[id]?.light[1], '--a': PREVIEW[id]?.light[3] }" /></span>
          <span class="half" :style="{ background: PREVIEW[id]?.dark[0] }"><i :style="{ '--s': PREVIEW[id]?.dark[1], '--a': PREVIEW[id]?.dark[3] }" /></span>
        </span>
        <span class="name">{{ themeName(id) }}</span>
      </button>
    </div>
    <div class="accents" role="radiogroup" :aria-label="t('appearance.accentTitle')">
      <button
        type="button" class="acc" role="radio" :aria-checked="accent === null" :class="{ on: accent === null }" :disabled="disabled"
        :title="inheritLabel.replace('{name}', accentName(inheritedAccent))" @click="emit('update:accent', null)"
      >
        <span class="dot" :style="{ background: swatch(inheritedAccent) }"><Check v-if="accent === null" :size="12" /></span>
        <span>{{ inheritLabel.replace('{name}', accentName(inheritedAccent)) }}</span>
      </button>
      <button
        v-for="id in ACCENTS" :key="id" type="button" class="acc" role="radio" :aria-checked="accent === id" :class="{ on: accent === id }" :disabled="disabled"
        @click="emit('update:accent', id)"
      >
        <span class="dot" :style="{ background: swatch(id) }"><Check v-if="accent === id" :size="12" /></span>
        <span>{{ accentName(id) }}</span>
      </button>
    </div>
  </div>
</template>

<style scoped>
.picker { display: grid; gap: 14px; }
.looks { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 10px; }
.look { border-radius: var(--r-md); padding: 6px; background: var(--bg-card); box-shadow: 0 0 0 1px var(--border); text-align: left; transition: box-shadow var(--dur-fast); }
.look.on { box-shadow: 0 0 0 2px var(--accent); }
.look:disabled { opacity: 0.6; cursor: default; }
.pv { display: grid; grid-template-columns: 1fr 1fr; height: 56px; border-radius: var(--r-sm); overflow: hidden; }
.half { display: grid; place-items: center; }
.half i { width: 60%; height: 50%; display: grid; grid-template-rows: 1fr 4px; gap: 3px; }
.half i::before { content: ''; border-radius: 3px; background: var(--s); }
.half i::after { content: ''; border-radius: 2px; background: var(--a); width: 55%; }
.pv.inherit { grid-template-columns: 30% 1fr; grid-template-rows: 1fr 1fr; gap: 4px; padding: 6px; background: var(--bg-column); }
.pv.inherit span { border-radius: 3px; background: var(--bg-card); box-shadow: 0 0 0 1px var(--border); }
.pv.inherit span:first-child { grid-row: span 2; }
.name { display: block; margin-top: 8px; font-weight: 500; font-size: var(--fs-sm); }
.accents { display: flex; flex-wrap: wrap; gap: 6px; }
.acc { display: inline-flex; align-items: center; gap: 7px; height: 30px; padding: 0 10px 0 6px; border-radius: var(--r-full); box-shadow: 0 0 0 1px var(--border-strong); font-size: var(--fs-sm); }
.acc.on { box-shadow: 0 0 0 2px var(--accent); font-weight: 500; }
.acc:disabled { opacity: 0.6; cursor: default; }
.dot { width: 18px; height: 18px; border-radius: 50%; display: grid; place-items: center; color: var(--text-on-accent); box-shadow: inset 0 0 0 1px var(--border); }
</style>
