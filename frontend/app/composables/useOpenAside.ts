import type { Ref } from 'vue'
import { Columns2, SquareArrowOutUpRight } from 'lucide-vue-next'
import type { MenuItem } from '~/components/ui/Menu.vue'
import { useTabs, tabsEnabled } from './useTabs'
import { useBreakpoint } from './useBreakpoint'
import { translate as t } from './useI18n'

/** Entrées de menu « nouvel onglet » et « sur le côté » d'un écran ; aucune quand la barre d'onglets est masquée. */
export function useOpenAside(wsId: Ref<string>) {
  const tabs = useTabs(wsId)
  const { isTablet } = useBreakpoint()
  return (path: string): MenuItem[] => {
    if (!tabsEnabled.value) return []
    return [
      { label: t('tabs.openInNew'), icon: SquareArrowOutUpRight, onSelect: () => tabs.open(path) },
      // L'écran partagé n'existe pas sur un écran étroit.
      ...(isTablet.value ? [] : [{ label: t('tabs.openSide'), icon: Columns2, onSelect: () => tabs.openSidePath(path) }]),
    ]
  }
}
