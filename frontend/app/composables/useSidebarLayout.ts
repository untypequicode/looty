import { computed, ref, type Component, type Ref } from 'vue'
import { useMemberPrefs, useUserPrefs } from './usePrefs'
import { useNavDefs } from './useNavDefs'
import { SECTION_KEYS, inBar, ordered, place, type SidebarPrefs } from '~/utils/sidebarLayout'

/**
 * Barre latérale personnalisable, propre à chaque espace (préférences du membre) :
 * place et ordre des liens principaux, ordre et visibilité des sections (favoris, tableaux, documents).
 */
export interface NavDef {
  icon: Component
  label: () => string
  to: () => string
  exact?: boolean
  badge?: () => number | undefined
  /** Masqué par le rôle (ex. tableaux non visibles). */
  when?: () => boolean
  /** Dans la barre d'office ; sinon dans « Outils ». */
  main?: () => boolean
  /** Ancienne barre : absent tant que la personne ne l'ajoute pas. */
  hiddenInV1?: boolean
}
interface Prefs { sidebar?: SidebarPrefs; [k: string]: unknown }

const customizeOpen = ref(false)

/** Version de la barre, propre au compte. 1 : l'ancienne, gardée par les comptes d'avant la nouvelle. */
export function useSidebarVersion() {
  const { prefs, update } = useUserPrefs()
  return {
    legacy: computed(() => prefs.value.sidebarV === 1),
    /** Venu de l'ancienne barre : peut y revenir. */
    switched: computed(() => prefs.value.sidebarV === 2),
    /** La nouvelle barre est proposée tant que la personne ne l'a ni prise ni refusée. */
    offered: computed(() => prefs.value.sidebarV === 1 && prefs.value.sidebarNew !== false),
    setLegacy: (v: boolean) => update({ sidebarV: v ? 1 : 2 }),
    dismiss: () => update({ sidebarNew: false }),
  }
}

export function useSidebarLayout(wsId: Ref<string>, sectionWhen?: Record<string, () => boolean>) {
  const defs = useNavDefs(wsId)
  const { legacy } = useSidebarVersion()
  const { prefs, update } = useMemberPrefs<Prefs>(wsId)
  const sb = computed<SidebarPrefs>(() => prefs.value?.sidebar ?? {})
  const byDefault = (k: string) => (legacy.value ? !defs[k]?.hiddenInV1 : !!defs[k]?.main?.())
  const isInBar = (k: string) => inBar(k, byDefault(k), sb.value)
  const available = computed(() => Object.keys(defs).filter((k) => defs[k]!.when?.() ?? true))
  const all = computed(() => ordered(available.value, sb.value.order)
    .map((k) => { const d = defs[k]!; return { key: k, icon: d.icon, label: d.label(), to: d.to(), exact: d.exact, badge: d.badge?.() } }))
  const items = computed(() => all.value.filter((i) => isInBar(i.key)))
  /** Le reste : le tiroir « Outils ». */
  const tools = computed(() => (legacy.value ? [] : all.value.filter((i) => !isInBar(i.key))))
  /** Ordre d'affichage de chaque section visible (undefined = masquée). */
  const sections = computed<Record<string, number | undefined>>(() => {
    const out: Record<string, number | undefined> = {}
    ordered([...SECTION_KEYS], sb.value.sectionOrder).forEach((k, i) => {
      out[k] = sb.value.sectionHidden?.includes(k) || !(sectionWhen?.[k]?.() ?? true) ? undefined : i
    })
    return out
  })
  const save = (next: SidebarPrefs) => update({ sidebar: next })
  const reset = () => update({ sidebar: null })
  const move = (k: string, bar: boolean) => save(place(sb.value, k, bar, byDefault(k)))
  const hideSection = (k: string) => save({ ...sb.value, sectionHidden: [...(sb.value.sectionHidden ?? []), k] })
  return { defs, all, items, tools, sections, customizeOpen, sb, byDefault, isInBar, save, reset, move, hideSection }
}
