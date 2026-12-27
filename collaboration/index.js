const { Server } = require('@hocuspocus/server')
const { Database } = require('@hocuspocus/extension-database')
const { Pool } = require('pg')
const Y = require('yjs')
const { CallRooms, isCallRoom, parseRoom, limitsOf } = require('./calls')
const { withRetry, pgText, authErrorForStatus, retryFailedStores, describeRefusal, nextRevalidation, applyAccess, sessionCookieInfo, createRefusalLimiter } = require('./resilience')

const pool = new Pool({
  connectionString: process.env.DATABASE_URL || 'postgresql://postgres:postgres@localhost:5432/looty_db',
  // Base morte : l'échec est rapide (et relancé) au lieu de rester suspendu indéfiniment.
  connectionTimeoutMillis: 5000,
  idleTimeoutMillis: 30000,
  max: 5,
})

// Filet de sécurité : une promesse rejetée ou une exception oubliée ne doit pas tuer le
// processus (les documents en mémoire non enregistrés seraient perdus).
process.on('unhandledRejection', (e) => console.error('Unhandled rejection', e))
process.on('uncaughtException', (e) => console.error('Uncaught exception', e))

// URL interne du backend Rust, utilisée pour vérifier les droits d'accès aux documents.
const BACKEND_URL = (process.env.BACKEND_URL || 'http://backend:8080').replace(/\/$/, '')

const UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i
// Fichier texte d'un projet (mini-site, LaTeX) : document « file:<id> », texte dans Y.Text('content').
const FILE_PREFIX = 'file:'
const fileId = (name) => (name.startsWith(FILE_PREFIX) && UUID_RE.test(name.slice(FILE_PREFIX.length)) ? name.slice(FILE_PREFIX.length) : null)
// Canevas d'une page (tableau blanc) : document « canvas:<page> », éléments dans Y.Map('elements').
const CANVAS_PREFIX = 'canvas:'
const canvasId = (name) => (name.startsWith(CANVAS_PREFIX) && UUID_RE.test(name.slice(CANVAS_PREFIX.length)) ? name.slice(CANVAS_PREFIX.length) : null)

/** Nombre d'éléments présents et textes / liens (recherche, graphe) d'un canevas. */
function canvasSummary(state) {
  const doc = new Y.Doc()
  Y.applyUpdate(doc, state)
  let count = 0
  const parts = []
  for (const el of doc.getMap('elements').values()) {
    if (!el || el.isDeleted) continue
    count++
    if (typeof el.text === 'string' && el.text) parts.push(el.text)
    if (typeof el.link === 'string' && el.link) parts.push(el.link)
  }
  doc.destroy()
  return { count, text: parts.join('\n').slice(0, 200000) }
}

/** État Yjs initial d'un fichier jamais ouvert en direct : son texte. */
function textState(text) {
  const doc = new Y.Doc()
  doc.getText('content').insert(0, text || '')
  const state = Buffer.from(Y.encodeStateAsUpdate(doc))
  doc.destroy()
  return state
}

const { SLIDES_SCHEMA, slidesId, slidesSummary, initialSlidesState } = require('./slides')
const { slidesExport } = require('./slidesExport')
const { isNotebookPath, notebookText, notebookFromRow } = require('./notebook')

function stateText(state) {
  const doc = new Y.Doc()
  Y.applyUpdate(doc, state)
  const text = doc.getText('content').toString()
  doc.destroy()
  return text
}

/**
 * Formules LaTeX et diagrammes Mermaid : leur source était un attribut (la dernière version
 * enregistrée écrasait les autres), c'est désormais le texte du nœud, fusionné caractère par
 * caractère. Conversion unique des anciens documents ; renvoie null s'il n'y a rien à faire.
 */
const SOURCE_NODES = { mathBlock: 'latex', mathInline: 'latex', mermaid: 'code' }
/** Version du format des documents : les interfaces plus anciennes sont refusées. */
const DOC_SCHEMA = 5
function convertSources(state) {
  const doc = new Y.Doc()
  try {
    Y.applyUpdate(doc, state)
    const legacy = []
    const walk = (node) => {
      if (node instanceof Y.XmlElement) {
        const key = SOURCE_NODES[node.nodeName]
        if (key && node.getAttribute(key) && node.length === 0) legacy.push([node, key])
      }
      if (node instanceof Y.XmlElement || node instanceof Y.XmlFragment) node.toArray().forEach(walk)
    }
    walk(doc.getXmlFragment('default'))
    if (!legacy.length) return null
    doc.transact(() => {
      for (const [node, key] of legacy) {
        node.insert(0, [new Y.XmlText(String(node.getAttribute(key)))])
        node.removeAttribute(key)
      }
    })
    return Buffer.from(Y.encodeStateAsUpdate(doc))
  } finally {
    doc.destroy()
  }
}

// Document Yjs vide contenant un paragraphe (évite un crash TipTap sur document vide)
const EMPTY_DOC = Buffer.from('0101ecc4b5ab070007010764656661756c74030970617261677261706800', 'hex')

/**
 * Historique des versions : une version par session d'édition (même auteur, dix minutes
 * au plus). La dernière version automatique est mise à jour tant que la session dure,
 * sinon une nouvelle est créée. L'élagage est fait par le backend (revisions.rs).
 */
const REVISION_MIN_MS = 60_000
const lastRevisionAt = new Map()
async function recordRevision(pageId, state, userId, { final = false } = {}) {
  // Au plus une écriture par minute et par document, sauf à la fermeture (l'état final a toujours sa version).
  const now = Date.now()
  if (!final && now - (lastRevisionAt.get(pageId) ?? 0) < REVISION_MIN_MS) return
  lastRevisionAt.set(pageId, now)
  try {
    const updated = await pool.query(
      `UPDATE page_revisions r SET yjs_state = $2, title = p.title, updated_at = NOW()
       FROM pages_all p
       WHERE p.id = $1 AND r.id = (
         SELECT id FROM page_revisions WHERE page_id = $1 ORDER BY updated_at DESC LIMIT 1
       ) AND r.kind = 'auto' AND r.via IS NULL AND r.created_by IS NOT DISTINCT FROM $3::uuid AND r.created_at > NOW() - interval '10 minutes'`,
      [pageId, state, userId],
    )
    if (updated.rowCount === 0) {
      await pool.query(
        `INSERT INTO page_revisions (page_id, yjs_state, title, kind, created_by)
         SELECT id, $2, title, 'auto', $3::uuid FROM pages_all WHERE id = $1`,
        [pageId, state, userId],
      )
    }
  } catch (e) {
    console.error('Error recording revision', pageId, e.message)
  }
}

/**
 * Restauration d'une sauvegarde (backend : NOTIFY looty_restore) : les documents en mémoire
 * sont périmés. On ferme les connexions, on oublie les documents sans les enregistrer, et on
 * refuse brièvement les connexions pour laisser les pages ouvertes se recharger.
 */
const accessUrl = (documentName) => {
  const room = parseRoom(documentName)
  if (room) return `${BACKEND_URL}/api/calls/${room.kind}/${room.id}/access`
  const fid = fileId(documentName)
  // Canevas : les droits de sa page.
  const page = canvasId(documentName) ?? slidesId(documentName) ?? documentName
  return fid ? `${BACKEND_URL}/api/projects/files/${fid}/access` : `${BACKEND_URL}/api/pages/${page}/access`
}

/**
 * Droits revérifiés pendant les connexions : une personne retirée de l'espace ou bloquée
 * sur la page est déconnectée, une autre passée en lecture seule ne peut plus écrire.
 * Appelé quand le backend signale un changement de droits (NOTIFY looty_access), et
 * régulièrement en filet de sécurité.
 */
const revalFailures = new WeakMap()
/** Ferme le WebSocket de la connexion (code 4403) : le client se reconnecte et se ré-authentifie. */
function closeSocket(conn) {
  try {
    const ws = conn.webSocket
    if (ws && ws.readyState === 1) ws.close(4403, 'forbidden')
    else conn.close({ code: 4403, reason: 'forbidden' })
  } catch (e) {
    console.error('Close failed', e.message)
  }
}
let revalidating = null
let revalidateAgain = false
let revalidateForce = false
/** Résultats récents (clé identité+document -> { at, status, text }) : 15 s, jamais utilisés après un NOTIFY looty_access. */
const REVAL_CACHE_MS = 15_000
const revalCache = new Map()
async function revalidate(force = false) {
  if (force) revalidateForce = true
  if (revalidating) { revalidateAgain = true; return revalidating }
  revalidating = (async () => {
    try {
      do {
        revalidateAgain = false
        const bypass = revalidateForce
        revalidateForce = false
        const now = Date.now()
        for (const [k, v] of revalCache) if (now - v.at > REVAL_CACHE_MS) revalCache.delete(k)
        // Une seule requête par couple (identité, document) dans ce tour, résultat partagé.
        const groups = new Map()
        for (const [name, doc] of server.hocuspocus.documents) {
          for (const conn of doc.getConnections()) {
            const auth = conn.context?.auth
            if (!auth) continue
            const key = `${name}\n${auth.authorization || ''}\n${auth.cookie || ''}`
            let g = groups.get(key)
            if (!g) groups.set(key, g = { name, auth, conns: [], result: null })
            g.conns.push(conn)
          }
        }
        const fetchGroup = async (g, key) => {
          const cached = bypass ? null : revalCache.get(key)
          if (cached) { g.result = cached; return }
          try {
            const res = await fetch(accessUrl(g.name), { headers: g.auth, signal: AbortSignal.timeout(5_000) })
            const text = await res.text().catch(() => '')
            g.result = { at: Date.now(), status: res.status, text }
            // 5xx/429 : panne passagère, jamais mise en cache.
            if (res.status < 500 && res.status !== 429) revalCache.set(key, g.result)
          } catch {
            // Backend injoignable : on garde les connexions (et leurs compteurs d'échecs), on réessaiera.
          }
        }
        const applyGroup = (g) => {
          const { status, text } = g.result
          let parsed
          for (const conn of g.conns) {
            // 5xx, 429… : panne du backend, jamais un retrait de droits.
            const step = nextRevalidation(revalFailures.get(conn) || 0, status)
            if (step.action === 'keep') continue
            if (step.action === 'recheck') {
              revalFailures.set(conn, step.failures)
              console.warn(`revalidation: backend answered ${status} for ${g.name.slice(0, 64)}, rechecking soon`)
              setTimeout(() => scheduleRevalidate(), 5_000).unref()
              continue
            }
            revalFailures.delete(conn)
            if (step.action === 'forbid') {
              // Deux refus consécutifs : on ferme le WebSocket entier (et non un simple CLOSE au niveau du
              // document, que le client ignorait en restant « synchronisé »). Le client se reconnecte, repasse
              // par onAuthenticate et affiche lui-même le refus si l'accès est vraiment retiré.
              console.warn(`revalidation: closing ${g.name.slice(0, 64)} status=${status} body=${text.slice(0, 120).replace(/\s+/g, ' ')}`)
              closeSocket(conn)
              continue
            }
            if (parsed === undefined) { try { parsed = JSON.parse(text) } catch { parsed = null } }
            const access = parsed
            if (access) {
              if (applyAccess(conn, access) === 'downgraded') console.log(`revalidation: ${g.name.slice(0, 64)} is now read-only for a connection`)
              // Réglages d'appel modifiés par l'administrateur : mis à jour en place (l'objet est partagé avec la salle).
              const next = limitsOf(access)
              if (next && conn.context?.limits) Object.assign(conn.context.limits, next)
            }
          }
        }
        // Parallélisation par lots de 10 requêtes pour éviter la surcharge réseau/CPU
        const entries = [...groups]
        for (let i = 0; i < entries.length; i += 10) {
          await Promise.allSettled(entries.slice(i, i + 10).map(async ([key, g]) => {
            await fetchGroup(g, key)
            if (g.result) applyGroup(g)
          }))
        }
      } while (revalidateAgain)
    } finally {
      revalidating = null
    }
  })()
  return revalidating
}
let revalidateTimer = null
let revalidateTimerForce = false
/** `force` (NOTIFY looty_access) : ignore le cache de résultats pour qu'un retrait de droits soit appliqué tout de suite. */
function scheduleRevalidate(force = false) {
  clearTimeout(revalidateTimer)
  revalidateTimerForce = revalidateTimerForce || force
  revalidateTimer = setTimeout(() => {
    const f = revalidateTimerForce
    revalidateTimerForce = false
    revalidate(f).catch((e) => console.error('Access revalidation failed', e.message))
  }, revalidateTimerForce ? 2_000 : 5_000)
}
setInterval(() => scheduleRevalidate(), 300_000).unref()

/**
 * Ping WebSocket toutes les 15 s : le trafic reste bien en dessous du délai d'inactivité des proxys
 * (Traefik 120 s, nginx 60 s, Cloudflare 100 s). Le pong remet à zéro le délai d'inactivité de Hocuspocus.
 */
setInterval(() => {
  try {
    for (const peers of server.crossws.peers.values()) {
      for (const peer of peers) {
        try { peer.websocket.ping?.() } catch {}
      }
    }
  } catch (e) {
    console.error('Ping failed', e.message)
  }
}, 15_000).unref()

/**
 * Refus d'authentification : Hocuspocus ne transmet au client que `error.reason` (sinon
 * « permission-denied »), et l'interface s'en sert pour distinguer une panne passagère
 * (« auth-unavailable », « restoring » : elle réessaie) d'un refus définitif.
 */
const refusals = createRefusalLimiter()
const sha256 = (v) => require('crypto').createHash('sha256').update(v).digest('hex')
const authError = (reason) => Object.assign(new Error(reason), { reason })

let restoredAt = 0
const loadedAt = new Map()
/** Fichiers de projet dont le contenu a été remplacé par le backend (NOTIFY looty_file_reset). */
const resetAt = new Map()
/** Documents dont l'enregistrement a définitivement échoué (nom -> contextes), relancés toutes les 30 s. */
const failedStores = new Map()
let retryingFailed = false
setInterval(() => {
  if (retryingFailed || !failedStores.size) return
  retryingFailed = true
  try {
    const hp = server.hocuspocus
    // Chemin public de Hocuspocus : passe par le même `store` (donc ses gardes restauration/réinitialisation).
    const names = retryFailedStores(failedStores, hp.documents, (document, ctx) =>
      hp.storeDocumentHooks(document, {
        document, documentName: document.name, instance: hp, clientsCount: document.getConnectionsCount(),
        context: ctx.context, lastContext: ctx.lastContext, lastTransactionOrigin: { source: 'local', context: ctx.lastContext },
      }, true))
    if (names.length) console.log('Retrying failed stores:', names.join(', '))
  } catch (e) {
    console.error('Retry of failed stores failed', e.message)
  } finally {
    retryingFailed = false
  }
}, 30_000).unref()

// Arrêt : si la base reste injoignable, destroy() attendrait indéfiniment les documents non enregistrés
// (ils restent en mémoire). On journalise leurs noms et on quitte avant la fin du délai Docker (30 s).
const onStopSignal = () => {
  setTimeout(() => {
    console.error('Shutdown timeout, unsaved documents:', [...failedStores.keys()].join(', ') || '(none recorded)')
    process.exit(1)
  }, 20_000).unref()
}
for (const sig of ['SIGTERM', 'SIGINT', 'SIGQUIT']) process.on(sig, onStopSignal)

/** Salles d'appel (signalisation WebRTC en mémoire, voir calls.js et docs/adr/0019). */
const calls = new CallRooms(
  { maxParticipants: Number(process.env.LOOTY_CALL_MAX_PARTICIPANTS || 6) },
  { log: (m) => console.log(m), onPeople: savePeople },
)

/**
 * Copie des présences en base pour les applications sans signalisation (GET /api/calls/…/people). Une écriture à la fois,
 * dans l'ordre. Un échec est sans gravité : la ligne se périme seule, et le battement ci-dessous la rafraîchit.
 */
let presenceWrites = Promise.resolve()
function presenceQuery(sql, params) {
  presenceWrites = presenceWrites.then(() => pool.query(sql, params)).catch((e) => console.warn(`call presence: ${e.message}`))
}
function savePeople(room, people) {
  if (people.length) presenceQuery('INSERT INTO call_presence (room, people) VALUES ($1, $2) ON CONFLICT (room) DO UPDATE SET people = $2, seen_at = NOW()', [room, JSON.stringify(people)])
  else presenceQuery('DELETE FROM call_presence WHERE room = $1', [room])
}
presenceQuery('DELETE FROM call_presence', [])
setInterval(() => {
  const rooms = calls.busy()
  if (rooms.length) presenceQuery('UPDATE call_presence SET seen_at = NOW() WHERE room = ANY($1)', [rooms])
}, 30_000).unref()
function attachCall(name, connection, context) {
  const user = context?.user
  if (!user) return
  calls.attach(name, connection.socketId, (m) => connection.sendStateless(m), user, context?.limits)
}

const server = new Server({
  port: Number(process.env.PORT || 8082),
  // Ferme les connexions non authentifiées rapidement
  timeout: 30000,
  // Enregistrement groupé : 3 s après la dernière modification, 20 s au plus (le dernier départ enregistre tout de suite).
  debounce: 3000,
  maxDebounce: 20000,

  /** Sonde de vie (Docker/Traefik) : répond sans toucher la base. Rejeter sans erreur court-circuite la réponse par défaut. */
  async onRequest({ request, response }) {
    if (request.method === 'GET' && (request.url || '').split('?')[0] === '/health') {
      response.writeHead(200, { 'Content-Type': 'text/plain' })
      response.end('ok')
      return Promise.reject()
    }
  },

  /**
   * Chaque connexion à un document est autorisée par le backend, qui lit le
   * cookie de session transmis par le navigateur. Sans droit de lecture la
   * connexion est refusée ; sans droit d'écriture elle passe en lecture seule.
   */
  async onAuthenticate({ documentName, requestHeaders, requestParameters, connectionConfig, token }) {
    if (Date.now() - restoredAt < 8000) {
      throw authError('restoring')
    }
    const fid = fileId(documentName)
    const cid = canvasId(documentName)
    const sid = slidesId(documentName)
    const call = isCallRoom(documentName)
    if (!fid && !cid && !sid && !call && !UUID_RE.test(documentName)) {
      throw authError('invalid-document')
    }
    // Interface d'avant la version du format (onglet ouvert avant une mise à jour…) : elle ne
    // sait pas lire les formules et diagrammes convertis et les supprimerait du document.
    if (!fid && !cid && !sid && !call && Number(requestParameters?.get?.('schema') || 0) < DOC_SCHEMA) {
      throw authError('outdated-client')
    }
    // Présentation : son propre numéro de format (ADR 0023).
    if (sid && Number(requestParameters?.get?.('schema') || 0) < SLIDES_SCHEMA) {
      throw authError('outdated-client')
    }
    const cookie = requestHeaders.get ? requestHeaders.get('cookie') : requestHeaders.cookie
    const userAgent = requestHeaders.get ? requestHeaders.get('user-agent') : requestHeaders['user-agent']
    const header = (name) => (requestHeaders.get ? requestHeaders.get(name) : requestHeaders[name])
    const origin = header('origin')
    const forwardedFor = header('x-forwarded-for')
    const info = sessionCookieInfo(cookie, sha256)
    // Client = cookie de session (sinon adresse + navigateur) : un appareil resté avec une session périmée.
    const clientKey = info.hash || sha256(`${String(forwardedFor || '').split(',')[0].trim()}|${userAgent || ''}`).slice(0, 8)
    const refuse = (reason, status, backendReason) => {
      if (reason === 'unauthorized' || reason === 'unauthenticated') refusals.note(clientKey)
      console.warn(describeRefusal({
        reason, status, documentName, hasToken: !!(token && token.startsWith('looty_')), hasCookie: !!cookie, userAgent,
        cookieCount: info.count, cookieHash: info.hash, origin, forwardedFor, client: clientKey, backendReason,
      }))
      return authError(reason)
    }
    // Client refusé en boucle : réponse immédiate puis délai croissant, sans solliciter le backend.
    const limit = refusals.check(clientKey)
    if (limit.giveUp) throw refuse('session-expired')
    if (limit.delayMs) await new Promise((r) => setTimeout(r, limit.delayMs))
    // Jeton API optionnel (clients non navigateur), sinon cookie de session.
    const headers = {}
    if (token && token.startsWith('looty_')) headers.authorization = `Bearer ${token}`
    else if (cookie) headers.cookie = cookie
    else throw refuse('unauthenticated')
    let res
    try {
      res = await fetch(accessUrl(documentName), { headers, signal: AbortSignal.timeout(10_000) })
    } catch (e) {
      // Injoignable ou délai dépassé : transitoire, le client réessaie.
      console.error('Backend unreachable for auth', e.message)
      throw authError('auth-unavailable')
    }
    // Seuls 401/403/404 sont des refus définitifs ; 5xx/429 (backend qui redémarre) sont transitoires.
    const refusal = authErrorForStatus(res.status)
    if (refusal) {
      if (refusal === 'auth-unavailable') console.error('Backend auth check failed', res.status)
      // Corps de la réponse du backend dans le journal : distingue session expirée, droits retirés…
      const body = await res.text().catch(() => '')
      console.warn(`backend refusal status=${res.status} doc=${documentName.slice(0, 64)} body=${body.slice(0, 120).replace(/\s+/g, ' ')}`)
      let backendReason
      try { backendReason = JSON.parse(body).reason } catch { /* corps non JSON */ }
      throw refuse(refusal, res.status, backendReason)
    }
    refusals.success(clientKey)
    const access = await res.json()
    // Salle d'appel : aucun document partagé, uniquement des messages de signalisation.
    connectionConfig.readOnly = call ? true : !access.can_write
    // Les en-têtes d'authentification restent dans le contexte pour revérifier les droits
    // pendant la connexion (voir revalidate).
    return { user: { id: access.user_id, name: access.name }, auth: headers, limits: limitsOf(access) }
  },

  /** Salles d'appel : la connexion devient observatrice (liste des participants). */
  async connected({ documentName, connection, context }) {
    if (!isCallRoom(documentName)) return
    attachCall(documentName, connection, context)
  },

  /** Messages de signalisation : join, leave, state, signal. */
  async onStateless({ documentName, connection, payload }) {
    if (!isCallRoom(documentName)) return
    attachCall(documentName, connection, connection.context ?? {})
    calls.handle(documentName, connection.socketId, payload)
  },

  async onDisconnect({ documentName, socketId }) {
    if (isCallRoom(documentName)) calls.detach(documentName, socketId)
  },

  extensions: [
    new Database({
      fetch: async ({ documentName }) => {
        if (isCallRoom(documentName)) return null
        loadedAt.set(documentName, Date.now())
        const cid = canvasId(documentName)
        if (cid) {
          // Erreur de lecture : la connexion échoue (jamais un canevas vide enregistré à la place).
          const res = await pool.query('SELECT canvas_state FROM pages WHERE id = $1', [cid])
          const state = res.rows[0]?.canvas_state
          return state && state.length > 0 ? state : null
        }
        const sid = slidesId(documentName)
        if (sid) {
          const res = await pool.query('SELECT slides_state FROM pages WHERE id = $1', [sid])
          const state = res.rows[0]?.slides_state
          // Présentation neuve : le serveur fournit la première diapositive (même document pour tout le monde).
          if (state && state.length > 0) return state
          return res.rows[0] ? initialSlidesState() : null
        }
        const fid = fileId(documentName)
        if (fid) {
          try {
            const res = await pool.query('SELECT yjs_state, content, path FROM project_files WHERE id = $1', [fid])
            const row = res.rows[0]
            if (isNotebookPath(row?.path)) {
              const nb = notebookFromRow(row)
              if (nb.built && row) {
                // Enregistré tout de suite (si personne n'a écrit entre-temps) : la conversion n'a lieu qu'une fois.
                const saved = await pool.query('UPDATE project_files SET yjs_state = $1 WHERE id = $2 AND yjs_state IS NOT DISTINCT FROM $3', [nb.state, fid, row.yjs_state])
                if (saved.rowCount === 0) {
                  const again = await pool.query('SELECT yjs_state FROM project_files WHERE id = $1', [fid])
                  if (again.rows[0]?.yjs_state?.length > 0) return again.rows[0].yjs_state
                }
              }
              return nb.state
            }
            if (row?.yjs_state && row.yjs_state.length > 0) return row.yjs_state
            return textState(row?.content ?? '')
          } catch (e) {
            // Jamais un document vide à la place : son enregistrement effacerait le fichier.
            console.error('Error fetching file', fid, e.message)
            throw e
          }
        }
        try {
          const res = await pool.query('SELECT yjs_state FROM pages WHERE id = $1', [documentName])
          const state = res.rows[0]?.yjs_state
          if (state && state.length > 0) {
            const converted = convertSources(state)
            if (!converted) return state
            // Enregistrée tout de suite (et seulement si personne n'a écrit entre-temps) : la
            // conversion n'a lieu qu'une fois, sinon deux conversions se fusionneraient en double.
            const saved = await pool.query('UPDATE pages SET yjs_state = $1 WHERE id = $2 AND yjs_state = $3', [converted, documentName, state])
            if (saved.rowCount === 1) {
              console.log('Converted LaTeX/Mermaid sources of', documentName)
              return converted
            }
            const again = await pool.query('SELECT yjs_state FROM pages WHERE id = $1', [documentName])
            return again.rows[0]?.yjs_state ?? state
          }
        } catch (e) {
          // Base injoignable : la connexion échoue (le client réessaie) plutôt que d'ouvrir un
          // document vide dont l'enregistrement remplacerait la page.
          console.error('Error fetching document', documentName, e.message)
          throw e
        }
        return EMPTY_DOC
      },
      /**
       * Hocuspocus (server/dist/hocuspocus-server.esm.js:1548-1568) : si `store` rejette, l'erreur est
       * journalisée (« Document stays in memory to avoid data loss ») et le document n'est PAS déchargé
       * (shouldUnloadDocument n'est évalué qu'après un enregistrement réussi). Aucune nouvelle
       * tentative n'est planifiée : la suivante a lieu à la prochaine modification, ou à l'arrêt
       * si un enregistrement est en attente (flushPendingStores). On réessaie donc ici, puis on
       * rejette pour que les modifications restent en mémoire plutôt que d'être perdues en silence.
       */
      store: async (payload) => {
        try {
          await storeDocument(payload)
          failedStores.delete(payload.documentName)
        } catch (e) {
          failedStores.set(payload.documentName, { context: payload.context, lastContext: payload.lastContext })
          throw e
        }
      },
    }),
    {
      afterUnloadDocument: async ({ documentName }) => {
        failedStores.delete(documentName)
        loadedAt.delete(documentName)
        lastRevisionAt.delete(documentName)
        resetAt.delete(documentName)
      },
    },
  ],
})

async function storeDocument({ documentName, state, context, lastContext, clientsCount }) {
  // Dernier client parti : le document va être déchargé, l'état final doit avoir sa version.
  const isFinal = clientsCount === 0
  if (isCallRoom(documentName)) return
  // Hocuspocus 4 : contexte de la dernière connexion ayant modifié le document.
  const userId = lastContext?.user?.id || context?.user?.id || null
  // Document chargé avant une restauration : ne jamais écraser les données restaurées.
  if ((loadedAt.get(documentName) ?? 0) < restoredAt) return
  const retry = (fn) => withRetry(fn, { onRetry: (e, n) => console.error('Store retry', n, documentName, e.message) })
  const cid = canvasId(documentName)
  if (cid) {
    const { count, text } = canvasSummary(state)
    await retry(() => pool.query(
      'UPDATE pages SET canvas_state = $1, canvas_count = $2, canvas_text = $3, canvas_updated_at = NOW(), updated_by = COALESCE($5::uuid, updated_by) WHERE id = $4',
      [state, count, pgText(text), cid, userId],
    ))
    return
  }
  const sid = slidesId(documentName)
  if (sid) {
    const { count, text } = slidesSummary(state)
    // Plan, notes et Markdown pour l'API publique (#550) : calculés ici pour que le backend ne lise jamais du Yjs.
    const { outline, markdown } = slidesExport(state)
    await retry(() => pool.query(
      'UPDATE pages SET slides_state = $1, slides_count = $2, slides_text = $3, slides_updated_at = NOW(), slides_outline = $6::jsonb, slides_markdown = $7, updated_by = COALESCE($5::uuid, updated_by) WHERE id = $4',
      [state, count, pgText(text), sid, userId, pgText(JSON.stringify(outline)), pgText(markdown)],
    ))
    // Versions (historique) : même mécanisme que les pages, l'état des diapositives à la place du texte.
    await recordRevision(sid, state, userId, { final: isFinal })
    return
  }
  const fid = fileId(documentName)
  if (fid) {
    // Contenu remplacé ailleurs (envoi, autre client) depuis le chargement : on n'écrase pas.
    if ((loadedAt.get(documentName) ?? 0) < (resetAt.get(documentName) ?? 0)) return
    await retry(async () => {
      const isNb = isNotebookPath((await pool.query('SELECT path FROM project_files WHERE id = $1', [fid])).rows[0]?.path)
      const text = pgText(isNb ? notebookText(state) : stateText(state))
      const r = await pool.query(
        'UPDATE project_files SET yjs_state = $1, content = $2, size = octet_length($2), updated_at = NOW(), updated_by = COALESCE($4::uuid, updated_by) WHERE id = $3 RETURNING project_id',
        [state, text, fid, userId],
      )
      if (r.rows[0]) await pool.query('UPDATE projects SET updated_at = NOW() WHERE id = $1', [r.rows[0].project_id])
    })
    return
  }
  await retry(() => pool.query(
    'UPDATE pages SET yjs_state = $1, updated_at = NOW(), updated_by = COALESCE($3::uuid, updated_by) WHERE id = $2',
    [state, documentName, userId],
  ))
  await recordRevision(documentName, state, userId, { final: isFinal })
}

server.listen()

function onNotification(msg) {
  const hp = server.hocuspocus
  if (msg.channel === 'looty_access') {
    scheduleRevalidate(true)
    return
  }
  if (msg.channel === 'looty_page_reset') {
    // Texte d'une page réécrit par le backend (agent IA) à partir de l'état enregistré : on le FUSIONNE
    // dans le document ouvert (CRDT) au lieu de l'abandonner, donc aucune frappe non enregistrée n'est
    // perdue ; les clients connectés reçoivent le changement en direct et le stockage normal suit.
    const name = msg.payload
    const doc = hp.documents.get(name)
    if (!doc) return
    pool.query('SELECT yjs_state FROM pages WHERE id = $1', [name]).then((res) => {
      const state = res.rows[0]?.yjs_state
      if (state && state.length > 0 && hp.documents.get(name) === doc) Y.applyUpdate(doc, state, 'backend')
    }).catch((e) => console.error('Page merge failed', name, e.message))
    return
  }
  if (msg.channel === 'looty_file_reset') {
    const name = FILE_PREFIX + msg.payload
    resetAt.set(name, Date.now())
    hp.closeConnections(name)
    const doc = hp.documents.get(name)
    failedStores.delete(name)
    if (doc) {
      hp.documents.delete(name)
      try { doc.destroy() } catch {}
    }
    return
  }
  restoredAt = Date.now()
  hp.closeConnections()
  for (const [name, doc] of hp.documents) {
    hp.documents.delete(name)
    try { doc.destroy() } catch {}
  }
  loadedAt.clear()
  resetAt.clear()
  failedStores.clear()
  console.log('Backup restored: documents unloaded')
}

// Connexion inactive du pool perdue (redémarrage de PostgreSQL) : signalée, sans arrêter le serveur.
pool.on('error', (e) => console.error('PostgreSQL pool error', e.message))

/** Écoute des notifications du backend, reprise automatiquement si la connexion tombe. */
async function listen() {
  let client
  try {
    client = await pool.connect()
    await client.query('LISTEN looty_restore')
    await client.query('LISTEN looty_file_reset')
    await client.query('LISTEN looty_access')
    await client.query('LISTEN looty_page_reset')
  } catch (e) {
    console.error('LISTEN failed, retrying in 5 s', e.message)
    client?.release(true)
    setTimeout(listen, 5000)
    return
  }
  client.on('notification', onNotification)
  client.once('error', (e) => {
    console.error('LISTEN connection lost, reconnecting', e.message)
    client.release(true)
    setTimeout(listen, 1000)
  })
}
listen()
console.log('Hocuspocus is listening on port', server.configuration?.port || 8082)
