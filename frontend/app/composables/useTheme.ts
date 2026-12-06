import { ref } from 'vue'
import { BUILT_IN, isAccent, isTheme, type AccentId, type ThemeId } from '~/utils/appearance'
import { loadThemeFonts } from '~/utils/themeFonts'

export type ThemeMode = 'system' | 'light' | 'dark'

/**
 * Apparence de l'interface, posée sur <html> :
 * - classe `light` / `dark` : le mode (choix de cet appareil, sinon le défaut de l'instance) ;
 * - `data-look` : le thème (themes.css) ; `data-accent` : la couleur d'accent, absente si
 *   l'on garde celle du thème. Le thème et l'accent se résolvent dans useAppearance.
 * Les dernières valeurs sont gardées sur l'appareil pour éviter un éclair au chargement.
 */
const mode = ref<ThemeMode>('system')
const look = ref<ThemeId>(BUILT_IN.theme)
const accent = ref<AccentId>(BUILT_IN.accent)
let mql: MediaQueryList | null = null

function apply() {
  if (typeof document === 'undefined') return
  const root = document.documentElement
  const dark = mode.value === 'dark' || (mode.value === 'system' && !!mql?.matches)
  root.classList.toggle('light', !dark)
  root.classList.toggle('dark', dark)
  root.dataset.look = look.value
  loadThemeFonts(look.value)
  if (accent.value === 'theme') delete root.dataset.accent
  else root.dataset.accent = accent.value
}

export function initTheme() {
  if (typeof window === 'undefined') return
  const saved = localStorage.getItem('looty.theme') as ThemeMode | null
  if (saved === 'light' || saved === 'dark' || saved === 'system') mode.value = saved
  const l = localStorage.getItem('looty.look')
  if (isTheme(l)) look.value = l
  const a = localStorage.getItem('looty.accent')
  if (isAccent(a)) accent.value = a
  mql = window.matchMedia('(prefers-color-scheme: dark)')
  mql.addEventListener('change', apply)
  apply()
}

/** Mode choisi sur cet appareil (gardé). */
export function setTheme(m: ThemeMode) {
  mode.value = m
  localStorage.setItem('looty.theme', m)
  apply()
}

/** Cet appareil n'a jamais choisi de mode : le défaut de l'instance s'applique. */
export function hasOwnMode() {
  return typeof localStorage !== 'undefined' && !!localStorage.getItem('looty.theme')
}

/** Mode par défaut (instance ou compte) appliqué sans le garder comme choix de l'appareil. */
export function applyDefaultMode(m: ThemeMode) {
  if (hasOwnMode()) return
  mode.value = m
  apply()
}

/** Thème et accent résolus (personne › espace › instance). */
export function setAppearance(t: ThemeId, a: AccentId) {
  if (look.value === t && accent.value === a) return
  look.value = t
  accent.value = a
  try {
    localStorage.setItem('looty.look', t)
    localStorage.setItem('looty.accent', a)
  } catch { /* stockage indisponible : seul l'éclair au chargement revient */ }
  apply()
}

export function useTheme() {
  return { mode, look, accent, setTheme }
}
