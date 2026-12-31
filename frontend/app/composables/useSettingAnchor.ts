import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { SETTINGS_ENTRIES, SETTINGS_ITEMS, settingsPlace } from '~/utils/settingsRegistry'
import { useI18n } from './useI18n'

/**
 * Ligne ou section de réglage inscrite au registre : elle se montre et se signale quand l'adresse la désigne,
 * et dit sa portée quand elle diffère de celle de la page.
 */
export function useSettingAnchor(anchor: () => string | undefined) {
  const route = useRoute()
  const { t } = useI18n()
  const el = ref<HTMLElement | null>(null)
  const found = computed(() => !!anchor() && route.hash === `#${anchor()}`)
  function show() {
    if (!found.value) return
    const go = () => el.value?.scrollIntoView({ block: 'center' })
    nextTick(go)
    // Les sections au-dessus se remplissent après coup et la repoussent.
    setTimeout(go, 500)
  }
  onMounted(show)
  watch(found, show)
  const scope = computed(() => {
    const item = SETTINGS_ITEMS.find((i) => i.id === anchor())
    if (!item?.scope) return ''
    const entry = SETTINGS_ENTRIES.find((e) => e.id === settingsPlace(item.id)!.entry)!
    const page = entry.tabs?.find((x) => x.id === item.in)?.scope ?? entry.scope
    return item.scope === page ? '' : t(`settings.scope.${item.scope}`)
  })
  return { el, found, scope }
}
