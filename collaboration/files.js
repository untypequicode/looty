/**
 * Fichiers de projet (« file:<id> ») : enregistrement et remplacement sans perdre l'historique Yjs (issue #651).
 *
 * `project_files.yjs_state` garde un seul historique par fichier, du premier chargement à la suppression. Un contenu
 * remplacé par le backend (client MCP, version restaurée, envoi) y est une modification comme une autre
 * (backend/src/project_live.rs) : la fusionner dans le document ouvert ne ramène jamais l'ancien texte.
 */
const Y = require('yjs')
const { isNotebookPath, notebookText, notebookFromRow } = require('./notebook')
const { pgText } = require('./resilience')

function textState(text) {
  const doc = new Y.Doc()
  doc.getText('content').insert(0, text || '')
  const state = Buffer.from(Y.encodeStateAsUpdate(doc))
  doc.destroy()
  return state
}

function stateText(state) {
  const doc = new Y.Doc()
  Y.applyUpdate(doc, state)
  const text = doc.getText('content').toString()
  doc.destroy()
  return text
}

/** Fusion de l'état en mémoire et de celui de la base ; `behind` : la base savait quelque chose que le document ignorait. */
function mergeStates(state, saved) {
  if (!saved || !saved.length) return { state, behind: false }
  const doc = new Y.Doc()
  Y.applyUpdate(doc, state)
  let behind = false
  doc.on('update', () => { behind = true })
  Y.applyUpdate(doc, saved)
  const merged = behind ? Buffer.from(Y.encodeStateAsUpdate(doc)) : state
  doc.destroy()
  return { state: merged, behind }
}

/**
 * État d'un fichier à son ouverture. Construit depuis le texte la première fois, il est enregistré aussitôt : construit
 * deux fois (redémarrage du serveur), il aurait deux historiques sans lien, et un onglet resté ouvert doublerait le texte.
 */
async function loadFile(pool, id) {
  for (let i = 0; i < 5; i++) {
    const row = (await pool.query('SELECT yjs_state, content, path, blob_path FROM project_files WHERE id = $1', [id])).rows[0]
    if (!row) return textState('')
    const saved = row.yjs_state?.length > 0
    const { state, built } = isNotebookPath(row.path)
      ? notebookFromRow(row)
      : { state: saved ? row.yjs_state : textState(row.content), built: !saved }
    if (!built || row.blob_path) return state
    // Seulement si personne n'a écrit entre-temps, sinon on relit.
    const r = await pool.query(
      'UPDATE project_files SET yjs_state = $1 WHERE id = $2 AND yjs_state IS NOT DISTINCT FROM $3 AND content IS NOT DISTINCT FROM $4',
      [state, id, row.yjs_state, row.content],
    )
    if (r.rowCount === 1) return state
  }
  throw new Error('the file keeps changing')
}

/**
 * Enregistre un document ouvert. Un remplacement que le document n'a pas encore reçu est fusionné au lieu d'être écrasé.
 * Renvoie l'état à appliquer au document s'il était en retard, sinon null.
 */
async function storeFile(pool, id, state, userId) {
  const client = await pool.connect()
  let failure
  try {
    await client.query('BEGIN')
    const row = (await client.query('SELECT path, yjs_state, blob_path FROM project_files WHERE id = $1 FOR UPDATE', [id])).rows[0]
    // Supprimé, ou remplacé par un fichier binaire : plus rien à enregistrer.
    if (!row || row.blob_path) {
      await client.query('ROLLBACK')
      return null
    }
    const merged = mergeStates(state, row.yjs_state)
    const text = pgText(isNotebookPath(row.path) ? notebookText(merged.state) : stateText(merged.state))
    const r = await client.query(
      'UPDATE project_files SET yjs_state = $1, content = $2, size = octet_length($2), updated_at = NOW(), updated_by = COALESCE($4::uuid, updated_by) WHERE id = $3 RETURNING project_id',
      [merged.state, text, id, userId],
    )
    await client.query('UPDATE projects SET updated_at = NOW() WHERE id = $1', [r.rows[0].project_id])
    await client.query('COMMIT')
    return merged.behind ? merged.state : null
  } catch (e) {
    failure = e
    await client.query('ROLLBACK').catch(() => {})
    throw e
  } finally {
    client.release(failure)
  }
}

/** Enregistre tout de suite ce qu'un document ouvert n'a pas encore enregistré. Renvoie faux si l'enregistrement a échoué. */
async function flushDocument(hp, name, failedStores) {
  const doc = hp.documents.get(name)
  if (!doc) return true
  const id = `onStoreDocument-${name}`
  if (hp.debouncer.isDebounced(id)) await hp.debouncer.executeNow(id)
  // Enregistrement déjà en cours : on attend sa fin.
  else await doc.saveMutex.runExclusive(async () => {})
  return !failedStores.has(name)
}

module.exports = { textState, stateText, mergeStates, loadFile, storeFile, flushDocument }
