// node --test
import test from 'node:test'
import assert from 'node:assert/strict'

const match = (id, extra) => ({ id, startedAt: 1, endedAt: 2, blueScore: 3, orangeScore: 1, result: 'W', playlistId: 11, stats: { goals: 2, assists: 0, saves: 1, shots: 4, score: 500, demos: 0, mvps: 1 }, mmrDelta: 9, mmr: 1009, ...extra })
const session = (id, ...matches) => ({ id, startedAt: id, endedAt: id + 1, mmr: { 11: { start: 1000, current: 1009 } }, matches })

let disk = JSON.stringify({ version: 1, sessions: [session(20, match('a'), match('b'))] })
let full = false
globalThis.window = { __TAURI_INTERNALS__: { invoke: async (cmd, args) => {
  if (cmd === 'sessions_load') return disk
  if (full) throw new Error('disk full')
  disk = args.text
} } }
const { exportBackup, importBackup, isSaved, loaded, parseBackup, saved } = await import('./sessions.js')
await loaded
const ids = () => JSON.parse(disk).sessions.map((s) => `${s.id}:${s.matches.length}`)

test('a backup brings everything back on another PC', () => {
  const favorites = [{ primaryId: 'Epic|abc|0', name: 'Amigo' }]
  assert.deepEqual(parseBackup(exportBackup(favorites)), { sessions: JSON.parse(disk).sessions, favorites })
})

test('importing adds what is missing and never deletes', async () => {
  const backup = JSON.stringify({ version: 1, sessions: [session(30, match('d')), session(10, match('c')), session(20, match('a'))] })
  assert.deepEqual(await importBackup(backup), { added: 2, favorites: [] }) // de antes de los favoritos
  assert.deepEqual(ids(), ['10:1', '20:2', '30:1']) // la 20 tenía más partidas aquí
  assert.equal((await importBackup(backup)).added, 0)
  assert.ok(isSaved('c') && !isSaved('z'))
})

test('a file that is not a backup changes nothing', async () => {
  const before = disk
  const bad = ['', 'hola', 'null', '{}', '{"version":2,"sessions":[]}', '{"version":1,"sessions":[null]}',
    JSON.stringify({ version: 1, sessions: [session(40)] }),
    JSON.stringify({ version: 1, sessions: [session(40, match('x')), session('41', match('y'))] }),
    JSON.stringify({ version: 1, sessions: [session(40, match('x', { mmrDelta: '<b>' }))] }),
    JSON.stringify({ version: 1, sessions: [session(40, match('x', { stats: null }))] })]
  const ok = [session(40, match('x'))]
  for (const favorites of [{}, [null], [{ primaryId: 'Epic|a|0' }], [{ primaryId: '../x', name: 'a' }], [{ primaryId: 'Epic|a|0', name: 'a'.repeat(65) }]]) bad.push(JSON.stringify({ version: 1, sessions: ok, favorites }))
  for (const text of bad) await assert.rejects(importBackup(text), undefined, text)
  assert.equal(disk, before)
  const { sessions: [clean] } = parseBackup(JSON.stringify({ version: 1, sessions: [{ ...session(40, match('x', { result: 'draw', extra: 1 })), extra: 1 }] }))
  assert.deepEqual([clean.extra, clean.matches[0].extra, clean.matches[0].result], [undefined, undefined, null])
})

test('a failed save is reported, and the tray recording is not given up', async () => {
  assert.equal(await saved(), true)
  full = true
  await assert.rejects(importBackup(JSON.stringify({ version: 1, sessions: [session(50, match('e'))] })), /disk full/)
  assert.equal(await saved(), false)
})
