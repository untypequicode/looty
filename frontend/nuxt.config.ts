// https://nuxt.com/docs/api/configuration/nuxt-config
import { fileURLToPath } from 'node:url'
import { cpSync } from 'node:fs'
import { join } from 'node:path'
const backend = process.env.BACKEND_URL || 'http://backend:8080'
const collab = process.env.COLLAB_URL || 'http://collaboration:8082'
const isDev = process.env.NODE_ENV !== 'production'
// Python des notebooks (Pyodide) : le moteur est servi par l'application elle-même ;
// les bibliothèques (numpy, pandas…) se chargent à la demande depuis le CDN.
const pyodideDir = fileURLToPath(new URL('./node_modules/pyodide', import.meta.url))
// R des notebooks (WebR) : moteur, bibliothèques de base et Worker servis par l'application (aucun CDN) ; chargés à la demande.
const webrDir = fileURLToPath(new URL('./node_modules/webr/dist', import.meta.url))

// Les images de bibliothèques de WebR (*.data.gz) sont déjà compressées et décompressées par WebR : Nitro ajouterait
// « Content-Encoding: gzip » à cause de l'extension, le navigateur les décompresserait avant WebR (échec). « identity » l'en empêche.
// Python d'un notebook de portail : exécuté dans un cadre sans origine, qui ne peut charger que des fichiers partagés ainsi.
const open = { 'access-control-allow-origin': '*' }
const webrHeaders = { headers: { 'content-encoding': 'identity' } }

// La précompression de Nitro (compressPublicAssets) ne doit pas toucher WebR ni Pyodide : leurs réponses portent
// « content-encoding: identity » (voir ci-dessus), une variante .br/.gz y serait servie avec un en-tête faux. En
// production ils sont donc copiés après elle (hooks) : les compresser pour rien rallongeait beaucoup la construction.
const uncompressed = [{ dir: pyodideDir, baseURL: '/pyodide', maxAge: 86400 }, { dir: webrDir, baseURL: '/webr', maxAge: 86400 }]

export default defineNuxtConfig({
  compatibilityDate: '2026-10-01',
  devtools: { enabled: false },
  srcDir: 'app',
  serverDir: 'server',

  // Application entièrement authentifiée, temps réel et riche en éditeurs : rendu client.
  ssr: false,

  // Nouvelle version déployée : détectée toutes les 10 minutes (bandeau « Recharger »).
  experimental: { checkOutdatedBuildInterval: 10 * 60 * 1000 },

  css: ['~/assets/css/tokens.css', '~/assets/css/themes.css', ...['sumi', 'grille', 'metro', 'cocon', 'riso', 'surligneur', 'departs', 'tampon'].map((t) => `~/assets/css/themes/${t}.css`), '~/assets/css/themes/screens/calendar.css', '~/assets/css/themes/screens/mail.css', '~/assets/css/themes/screens/doc.css', '~/assets/css/themes/screens/home.css', '~/assets/css/themes/screens/board.css', '~/assets/css/themes/screens/tasks.css', '~/assets/css/overrides.css', '~/assets/css/loading.css', '~/assets/css/base.css', '~/assets/css/prose.css'],

  app: {
    head: {
      htmlAttrs: { lang: 'fr' },
      meta: [
        { name: 'viewport', content: 'width=device-width, initial-scale=1, viewport-fit=cover, interactive-widget=resizes-content' },
        { name: 'theme-color', content: '#0b0b0d', media: '(prefers-color-scheme: dark)' },
        { name: 'theme-color', content: '#fbfbfc', media: '(prefers-color-scheme: light)' },
        { name: 'apple-mobile-web-app-capable', content: 'yes' },
        { name: 'mobile-web-app-capable', content: 'yes' },
        { name: 'apple-mobile-web-app-title', content: 'Looty' },
        { name: 'apple-mobile-web-app-status-bar-style', content: 'default' },
      ],
      link: [
        // Application installable (iPhone : Partager → Sur l'écran d'accueil, requis pour les notifications).
        { rel: 'manifest', href: '/manifest.webmanifest' },
        { rel: 'apple-touch-icon', href: '/apple-touch-icon.png' },
      ],
    },
  },

  components: [{ path: '~/components', pathPrefix: true }],

  // En production le reverse proxy (Traefik) route /api, /uploads, /pages, /dav et /collab directement.
  // Ces règles servent de repli si le frontend est exposé seul ; /api/ws et /collab (WebSocket) passent par server/routes.
  routeRules: isDev
    ? { '/webr/**': webrHeaders, '/pyodide/**': { headers: open }, '/notebook-worker.js': { headers: open }, '/notebook-deps.js': { headers: open } }
    : {
        // redirect: 'manual' : les redirections du backend (callback OAuth -> /, /login...)
        // doivent atteindre le navigateur avec leur Set-Cookie, pas être suivies par le proxy.
        '/api/**': { proxy: { to: `${backend}/api/**`, fetchOptions: { redirect: 'manual' } } },
        '/uploads/**': { proxy: { to: `${backend}/uploads/**`, fetchOptions: { redirect: 'manual' } } },
        // Mini-sites publiés (projets).
        '/pages/**': { proxy: { to: `${backend}/pages/**`, fetchOptions: { redirect: 'manual' } } },
        // /dav et /.well-known/caldav : voir server/routes (corps PROPFIND / REPORT).
        // La page HTML ne doit pas être mise en cache : elle référence les fichiers de la
        // version déployée (eux sont immuables). Sinon un ancien index pointe vers des
        // fichiers supprimés au redéploiement (« error loading dynamically imported module »).
        '/**': { headers: { 'cache-control': 'no-cache' } },
        // Page d'accord d'un client MCP : jamais affichée dans une autre page (clic détourné).
        '/agreement/**': { headers: { 'x-frame-options': 'DENY' } },
        '/_nuxt/**': { headers: { 'cache-control': 'public, max-age=31536000, immutable' } },
        '/pyodide/**': { headers: { 'cache-control': 'public, max-age=86400', ...open } },
        '/notebook-worker.js': { headers: { 'cache-control': 'no-cache', ...open } },
        '/notebook-deps.js': { headers: { 'cache-control': 'no-cache', ...open } },
        '/webr/**': { headers: { 'cache-control': 'public, max-age=86400', ...webrHeaders.headers } },
        '/sw.js': { headers: { 'cache-control': 'no-cache' } },
      },

  nitro: {
    // Relais WebSocket de /api/ws et /collab (server/routes) quand aucun reverse proxy ne s'en charge.
    experimental: { websocket: true },
    // Précompression gzip + brotli des ressources publiques (servies selon Accept-Encoding).
    compressPublicAssets: { gzip: true, brotli: true },
    publicAssets: uncompressed,
    devProxy: {
      '/api': { target: `${backend}/api`, ws: true, changeOrigin: true },
      '/uploads': { target: `${backend}/uploads`, changeOrigin: true },
      '/pages': { target: `${backend}/pages`, changeOrigin: true },
      '/dav': { target: `${backend}/dav`, changeOrigin: true },
      '/.well-known/caldav': { target: `${backend}/.well-known/caldav`, changeOrigin: true },
      '/collab': { target: collab, ws: true, changeOrigin: true },
    },
  },

  hooks: {
    'nitro:init'(nitro) {
      if (isDev) return
      const all = nitro.options.publicAssets
      nitro.hooks.hook('rollup:before', () => {
        nitro.options.publicAssets = all.filter((a) => !uncompressed.some((u) => u.baseURL === a.baseURL))
      })
    },
    // Précompression terminée, index des ressources pas encore construit.
    'nitro:build:public-assets'(nitro) {
      nitro.options.publicAssets = [...uncompressed, ...nitro.options.publicAssets]
      for (const { dir, baseURL } of uncompressed) cpSync(dir, join(nitro.options.output.publicDir, baseURL), { recursive: true, filter: (f) => !f.endsWith('.d.ts') })
    },
  },

  runtimeConfig: {
    public: {
      // Vide = même origine. En dev, le proxy Nitro ne relaie pas les WebSockets :
      // on cible directement le backend et le serveur de collaboration.
      wsBase: isDev ? backend.replace(/^http/, 'ws') : '',
      collabUrl: isDev ? collab.replace(/^http/, 'ws') : '',
    },
  },

  modules: ['@vueuse/nuxt'],

  vite: {
    optimizeDeps: {
      include: ['gsap', 'lucide-vue-next', '@floating-ui/vue', 'katex', 'yjs'],
    },
  },
})
