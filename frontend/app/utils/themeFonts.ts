import type { ThemeId } from './appearance'

/**
 * Polices de chaque thème, livrées avec Looty (paquets @fontsource, aucun CDN) et chargées
 * seulement quand le thème est affiché. Les familles s'appellent « <Nom> Variable » pour les
 * polices variables (voir les jetons --font, --font-display et --font-mono de chaque thème).
 */
const INTER = () => [import('@fontsource-variable/inter'), import('@fontsource-variable/jetbrains-mono')]

const FONTS: Record<ThemeId, () => Promise<unknown>[]> = {
  nocturne: INTER,
  graphite: INTER,
  sumi: () => [
    import('@fontsource/zen-old-mincho/500'), import('@fontsource/zen-old-mincho/600'),
    import('@fontsource/zen-kaku-gothic-new/400'), import('@fontsource/zen-kaku-gothic-new/500'), import('@fontsource/zen-kaku-gothic-new/700'),
    import('@fontsource/dm-mono/400'), import('@fontsource/dm-mono/500'),
  ],
  grille: () => [import('@fontsource-variable/geist'), import('@fontsource-variable/geist-mono')],
  metro: () => [import('@fontsource-variable/overpass'), import('@fontsource-variable/overpass-mono')],
  cocon: () => [import('@fontsource-variable/figtree'), import('@fontsource-variable/jetbrains-mono')],
  riso: () => [import('@fontsource-variable/bricolage-grotesque'), import('@fontsource-variable/schibsted-grotesk'), import('@fontsource-variable/jetbrains-mono')],
  surligneur: () => [
    import('@fontsource-variable/newsreader'), import('@fontsource-variable/newsreader/wght-italic'),
    import('@fontsource-variable/ibm-plex-sans'), import('@fontsource/ibm-plex-mono/400'), import('@fontsource/ibm-plex-mono/500'),
  ],
  departs: () => [import('@fontsource-variable/big-shoulders-display/index'), import('@fontsource-variable/archivo'), import('@fontsource-variable/jetbrains-mono')],
  tampon: () => [import('@fontsource-variable/familjen-grotesk'), import('@fontsource/courier-prime/400'), import('@fontsource/courier-prime/700')],
}

const loaded = new Set<ThemeId>()

/** Charge (une fois) les polices du thème ; une erreur réseau laisse les polices de repli. */
export function loadThemeFonts(theme: ThemeId) {
  if (loaded.has(theme)) return
  loaded.add(theme)
  Promise.all(FONTS[theme]()).catch(() => loaded.delete(theme))
}
