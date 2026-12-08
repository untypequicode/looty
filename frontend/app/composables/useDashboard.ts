import { computed, type Ref } from 'vue'
import { useMemberPrefs } from './usePrefs'
import { bottomOf, GRID_COLS, type GridBox, type GridLimits } from './usePanelGrid'

/**
 * Accueil personnalisable (par membre et par espace) : widgets placés librement sur la même
 * grille de 12 colonnes que le tableau de bord Moodle (`AppPanelGrid`). Chaque changement est
 * enregistré tout de suite ; tant que rien n'est enregistré, la disposition par défaut s'affiche.
 */
export type WidgetId =
  | 'greeting' | 'stats' | 'agenda' | 'myTasks' | 'docs' | 'boards' | 'activity'
  | 'overdue' | 'toApprove' | 'favorites' | 'inbox' | 'notepad' | 'online' | 'month' | 'mail' | 'myEvents' | 'classes' | 'announcements'
/** Un widget : `i` est son identifiant (un seul exemplaire de chaque). */
export interface WidgetConf extends GridBox, GridLimits { i: WidgetId }
/** `grid` marque la disposition sur grille ; l'ancienne (liste `{ id, size }`) est convertie à la lecture. */
export interface DashboardPrefs { widgets: (WidgetConf | LegacyWidget)[]; saved: boolean; grid?: boolean; /** Disposition verrouillée : ni déplacement ni redimensionnement. */ locked?: boolean; /** Disposition choisie en connaissant le widget des cours. */ knowsClasses?: boolean }
interface LegacyWidget { id: WidgetId; size: 'half' | 'full' }

/**
 * Taille d'un widget ajouté (colonnes × lignes), et ses limites quand son contenu a une hauteur fixe :
 * la salutation et la ligne de chiffres ne grandissent pas (la grille ne propose que des tailles qui marchent).
 */
export const WIDGETS: ({ id: WidgetId; w: number; h: number } & GridLimits)[] = [
  { id: 'greeting', w: 12, h: 3, minW: 4, minH: 2, maxH: 3, fit: true },
  { id: 'stats', w: 12, h: 2, minW: 6, minH: 2, maxH: 2, fit: true },
  // Les cours du moment : hauteur à la mesure du contenu (réduite quand il n'y a rien), largeur au choix.
  { id: 'classes', w: 12, h: 8, minW: 4, autoH: true, fit: true },
  { id: 'announcements', w: 12, h: 6 },
  { id: 'agenda', w: 6, h: 9 },
  { id: 'myTasks', w: 6, h: 9 },
  { id: 'docs', w: 6, h: 9 },
  { id: 'toApprove', w: 6, h: 9 },
  { id: 'overdue', w: 6, h: 9 },
  { id: 'myEvents', w: 6, h: 9 },
  { id: 'month', w: 6, h: 9 },
  { id: 'inbox', w: 6, h: 9 },
  { id: 'favorites', w: 6, h: 9 },
  { id: 'notepad', w: 6, h: 9 },
  { id: 'mail', w: 6, h: 9 },
  { id: 'online', w: 6, h: 9 },
  { id: 'boards', w: 12, h: 9 },
  { id: 'activity', w: 12, h: 10 },
]
const sizeOf = (id: WidgetId) => WIDGETS.find((w) => w.id === id)!

/** Place des widgets les uns après les autres, de gauche à droite, une ligne à la fois. */
function flow(list: { id: WidgetId; w?: number }[]): WidgetConf[] {
  const out: WidgetConf[] = []
  let x = 0, y = 0, rowH = 0
  for (const it of list) {
    const d = sizeOf(it.id)
    const w = it.w ?? d.w
    if (x + w > GRID_COLS) { y += rowH; x = 0; rowH = 0 }
    out.push({ i: it.id, x, y, w, h: d.h })
    x += w
    rowH = Math.max(rowH, d.h)
  }
  return out
}
/** Limites du widget, et taille ramenée dans ces limites (une disposition enregistrée avant elles peut en sortir). */
export function withLimits(list: WidgetConf[]): WidgetConf[] {
  return list.map((b) => {
    const { minW, minH, maxH, fit, autoH } = sizeOf(b.i)
    const w = Math.max(b.w, minW ?? 1)
    const h = Math.min(Math.max(b.h, minH ?? 1), maxH ?? Infinity)
    return { ...b, w, h, minW, minH, maxH, fit, autoH }
  })
}
export const DEFAULT_LAYOUT: WidgetConf[] = flow([
  { id: 'greeting' }, { id: 'classes' }, { id: 'stats' },
  // Deux colonnes calmes (7 + 5) : aujourd'hui et mes tâches à gauche, documents et activité à droite.
  { id: 'agenda', w: 7 }, { id: 'docs', w: 5 }, { id: 'myTasks', w: 7 }, { id: 'activity', w: 5 },
  { id: 'toApprove', w: 7 }, { id: 'boards' },
])

export function useDashboard(wsId: Ref<string>) {
  const { prefs, loaded, update } = useMemberPrefs<{ dashboard?: DashboardPrefs | null }>(wsId)
  const saved = computed(() => !!prefs.value?.dashboard?.saved)
  const layout = computed<WidgetConf[]>(() => withLimits(rawLayout()))
  function rawLayout(): WidgetConf[] {
    const d = prefs.value?.dashboard
    if (!d?.widgets?.length) return DEFAULT_LAYOUT
    const known = (id: string) => WIDGETS.some((x) => x.id === id)
    if (d.grid) return (d.widgets as WidgetConf[]).filter((x) => known(x.i))
    // Ancienne liste (ordre + demi/pleine largeur) : convertie en grille, dans le même ordre.
    const list = (d.widgets as LegacyWidget[]).filter((x) => known(x.id))
    // Disposition antérieure au widget des cours : il s'ajoute après la salutation (il ne
    // s'affiche que s'il y a un cours relié aujourd'hui) jusqu'à la prochaine personnalisation.
    if (!d.knowsClasses && !list.some((x) => x.id === 'classes')) {
      list.splice(list.findIndex((x) => x.id === 'greeting') + 1, 0, { id: 'classes', size: 'full' })
    }
    return flow(list.map((x) => ({ id: x.id, w: x.size === 'full' ? GRID_COLS : 6 })))
  }
  // Seule la position est enregistrée ; les limites viennent toujours de WIDGETS.
  const locked = computed(() => !!prefs.value?.dashboard?.locked)
  const store = (widgets: WidgetConf[], lock: boolean) => update({ dashboard: { widgets: widgets.map(({ i, x, y, w, h }) => ({ i, x, y, w, h })), saved: true, grid: true, knowsClasses: true, locked: lock } })
  const save = (widgets: WidgetConf[]) => store(widgets, locked.value)
  const setLocked = (v: boolean) => store(layout.value, v)
  /** Nouvelles positions après un déplacement ou un redimensionnement. */
  function move(boxes: GridBox[]) {
    const at = new Map(boxes.map((b) => [b.i, b]))
    return save(layout.value.map((w) => ({ ...w, ...at.get(w.i), i: w.i })))
  }
  const has = (id: WidgetId) => layout.value.some((w) => w.i === id)
  const remove = (id: WidgetId) => save(layout.value.filter((w) => w.i !== id))
  function add(id: WidgetId) {
    if (has(id)) return Promise.resolve()
    const d = sizeOf(id)
    return save([...layout.value, { i: id, x: 0, y: bottomOf(layout.value), w: d.w, h: d.h }])
  }
  /** Retour à la disposition par défaut (la clé est supprimée). */
  const reset = () => update({ dashboard: null })
  return { layout, saved, loaded, locked, setLocked, move, add, remove, has, reset }
}
