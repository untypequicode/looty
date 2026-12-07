// Polices de chaque thème (paquets @fontsource, aucun CDN), chargées seulement quand le thème est affiché.
// Mêmes familles que frontend/app/utils/themeFonts.ts ; pour les polices à graisses fixes, seul le sous-ensemble latin
// est pris (le site est en français et en anglais : pas les centaines de fichiers du japonais).
type Loader = () => Promise<unknown>[]
const INTER: Loader = () => [import('@fontsource-variable/inter'), import('@fontsource-variable/jetbrains-mono')]

const FONTS: Record<string, Loader> = {
  nocturne: INTER,
  graphite: INTER,
  sumi: () => [
    import('@fontsource/zen-old-mincho/latin-500.css'), import('@fontsource/zen-old-mincho/latin-600.css'),
    import('@fontsource/zen-kaku-gothic-new/latin-400.css'), import('@fontsource/zen-kaku-gothic-new/latin-500.css'), import('@fontsource/zen-kaku-gothic-new/latin-700.css'),
    import('@fontsource/dm-mono/latin-400.css'), import('@fontsource/dm-mono/latin-500.css'),
  ],
  grille: () => [import('@fontsource-variable/geist'), import('@fontsource-variable/geist-mono')],
  metro: () => [import('@fontsource-variable/overpass'), import('@fontsource-variable/overpass-mono')],
  cocon: () => [import('@fontsource-variable/figtree'), import('@fontsource-variable/jetbrains-mono')],
  riso: () => [import('@fontsource-variable/bricolage-grotesque'), import('@fontsource-variable/schibsted-grotesk'), import('@fontsource-variable/jetbrains-mono')],
  surligneur: () => [
    import('@fontsource-variable/newsreader'), import('@fontsource-variable/newsreader/wght-italic'),
    import('@fontsource-variable/ibm-plex-sans'), import('@fontsource/ibm-plex-mono/latin-400.css'), import('@fontsource/ibm-plex-mono/latin-500.css'),
  ],
  departs: () => [import('@fontsource-variable/big-shoulders-display'), import('@fontsource-variable/archivo'), import('@fontsource-variable/jetbrains-mono')],
  tampon: () => [import('@fontsource-variable/familjen-grotesk'), import('@fontsource/courier-prime/latin-400.css'), import('@fontsource/courier-prime/latin-700.css')],
}

const loaded = new Set<string>()
function load(id: string) {
  if (loaded.has(id) || !FONTS[id]) return
  loaded.add(id)
  Promise.all(FONTS[id]()).catch(() => loaded.delete(id))
}

const root = document.documentElement
// Le thème affiché ; la galerie (data-all-fonts sur <body>) les charge tous, pour ses aperçus.
load(root.dataset.look || 'nocturne')
if (document.body.hasAttribute('data-all-fonts')) Object.keys(FONTS).forEach(load)
// Le sélecteur de thème (Base.astro) prévient quand le choix change.
document.addEventListener('looty-look', (e) => load((e as CustomEvent<string>).detail))
