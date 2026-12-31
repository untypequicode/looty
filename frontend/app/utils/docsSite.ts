import { currentLocale } from '~/composables/useI18n'

/** Page de la documentation du site officiel, dans la langue de l'interface. */
export const docsSite = (path: string) => `https://looty.untypequicode.fr${currentLocale() === 'fr' ? '/fr' : ''}/docs/${path}`
