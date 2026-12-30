// Fichiers de projet : un seul historique Yjs par fichier, jamais deux textes à la suite (issue #651) (node --test).
const { test } = require('node:test')
const assert = require('node:assert')
const Y = require('yjs')
const { textState, stateText, mergeStates, loadFile, storeFile, flushDocument } = require('./files')

/** Une ligne de project_files en mémoire, avec les seules requêtes de files.js. */
function fakePool(row) {
  const same = (a, b) => (a == null || b == null ? a == b : Buffer.compare(Buffer.from(a), Buffer.from(b)) === 0)
  const log = []
  const query = async (sql, p = []) => {
    log.push(sql.split(' ')[0])
    if (sql.startsWith('SELECT')) return { rows: row ? [{ ...row }] : [] }
    if (sql.startsWith('UPDATE project_files') && sql.includes('IS NOT DISTINCT')) {
      if (!same(row.yjs_state, p[2]) || row.content !== p[3]) return { rowCount: 0, rows: [] }
      row.yjs_state = p[0]
      return { rowCount: 1, rows: [] }
    }
    if (sql.startsWith('UPDATE project_files')) { row.yjs_state = p[0]; row.content = p[1]; return { rowCount: 1, rows: [{ project_id: 'p' }] } }
    return { rowCount: 1, rows: [] }
  }
  return { query, log, connect: async () => ({ query, release: () => log.push('release') }) }
}
const open = (state) => { const d = new Y.Doc(); Y.applyUpdate(d, state); return d }
/** Même modification que project_live.rs : dans l'historique enregistré. */
function replaceIn(row, text) {
  const d = open(row.yjs_state)
  const t = d.getText('content')
  d.transact(() => { t.delete(0, t.length); t.insert(0, text) })
  row.yjs_state = Buffer.from(Y.encodeStateAsUpdate(d))
  row.content = text
}

test('the state built at the first opening is saved, so a restart gives the same one', async () => {
  const row = { path: 'index.html', content: 'modèle', yjs_state: null, blob_path: null }
  const pool = fakePool(row)
  const tab = open(await loadFile(pool, 'f'))
  Y.applyUpdate(tab, await loadFile(pool, 'f'))
  assert.strictEqual(tab.getText('content').toString(), 'modèle')
})

test('a file replaced while it is being opened is read again', async () => {
  const row = { path: 'index.html', content: 'ancien', yjs_state: null, blob_path: null }
  const pool = fakePool(row)
  const query = pool.query
  let once = true
  pool.query = async (sql, p) => { if (once && sql.startsWith('UPDATE')) { once = false; row.content = 'neuf' } return query(sql, p) }
  assert.strictEqual(stateText(await loadFile(pool, 'f')), 'neuf')
})

test('storing an open document never overwrites a replacement it has not received', async () => {
  const row = { path: 'index.html', content: 'modèle', yjs_state: textState('modèle'), blob_path: null }
  const pool = fakePool(row)
  const live = open(row.yjs_state)
  replaceIn(row, 'page A')
  const newer = await storeFile(pool, 'f', Buffer.from(Y.encodeStateAsUpdate(live)), null)
  assert.strictEqual(row.content, 'page A')
  Y.applyUpdate(live, newer)
  assert.strictEqual(live.getText('content').toString(), 'page A')
  assert.strictEqual(await storeFile(pool, 'f', Buffer.from(Y.encodeStateAsUpdate(live)), null), null)
  assert.strictEqual(pool.log.filter((x) => x === 'release').length, 2)
})

test('a file replaced by a binary one, or deleted, is left alone', async () => {
  const row = { path: 'a.txt', content: null, yjs_state: textState(''), blob_path: 'projects/x' }
  await storeFile(fakePool(row), 'f', textState('vieux'), null)
  assert.strictEqual(row.content, null)
  assert.strictEqual(await storeFile(fakePool(undefined), 'f', textState('vieux'), null), null)
})

test('merging tells whether the database was ahead', () => {
  const state = textState('x')
  assert.strictEqual(mergeStates(state, state).behind, false)
  assert.strictEqual(mergeStates(state, null).behind, false)
  const d = open(state)
  d.getText('content').delete(0, 1)
  assert.strictEqual(mergeStates(state, Buffer.from(Y.encodeStateAsUpdate(d))).behind, true)
})

test('flushing stores what is waiting, and says when it could not', async () => {
  const ran = []
  const hp = {
    documents: new Map([['file:f', { saveMutex: { runExclusive: async (fn) => { ran.push('wait'); await fn() } } }]]),
    debouncer: { isDebounced: () => true, executeNow: async (id) => { ran.push(id) } },
  }
  assert.strictEqual(await flushDocument(hp, 'file:f', new Map()), true)
  hp.debouncer.isDebounced = () => false
  assert.strictEqual(await flushDocument(hp, 'file:f', new Map([['file:f', {}]])), false)
  assert.strictEqual(await flushDocument(hp, 'file:absent', new Map()), true)
  assert.deepStrictEqual(ran, ['onStoreDocument-file:f', 'wait'])
})
