import test from 'node:test'
import assert from 'node:assert/strict'

const store = new Map()
globalThis.document = { documentElement: {} }
globalThis.localStorage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v), removeItem: (k) => store.delete(k) }
const { addMatch, getSession, readMmr, resetSession, touchSession } = await import('./session.js')

const MIN = 60000
const T = 1_800_000_000_000
const play = (end, extra) => addMatch({ id: String(end), startedAt: end - 6 * MIN, endedAt: end, blueScore: 0, orangeScore: 3, result: 'L', playlistId: 11, stats: { goals: 1 }, ...extra })

test('a session starts with its first match, and each MMR change goes to its match', () => {
  resetSession(T)
  readMmr(11, 1000, T, true)
  play(T + 10 * MIN)
  readMmr(11, 1000, T + 10.5 * MIN, true) // todavía no ha cambiado
  readMmr(11, 1009, T + 11 * MIN, true)
  const s = getSession()
  assert.equal(s.startedAt, T + 4 * MIN)
  assert.deepEqual([s.history[0].mmrDelta, s.history[0].mmr, s.history[0].result], [9, 1009, 'W']) // el rival abandonó: subió
  assert.deepEqual(s.mmrSession[11], { start: 1000, current: 1009 })
  assert.equal(s.sessionStats.goals, 1)
})

test('the MMR of the previous mode still lands after switching modes', () => {
  readMmr(10, 700, T + 12 * MIN, true)
  play(T + 20 * MIN, { playlistId: 11 })
  readMmr(11, 1000, T + 21 * MIN, false)
  assert.deepEqual([getSession().history[0].mmrDelta, getSession().mmrActivePlaylist], [-9, 10])
  readMmr(13, 900, T + 21 * MIN, false) // modo sin jugar: solo se recuerda
  assert.equal(getSession().mmrSession[13], undefined)
})

test('a mode first played with the window closed still gets its first delta', () => {
  readMmr(13, 850, T + 22 * MIN, false) // leído antes de jugarlo
  play(T + 27 * MIN, { playlistId: 13 })
  readMmr(13, 841, T + 28 * MIN, false)
  const s = getSession()
  assert.equal(s.history[0].mmrDelta, -9)
  assert.deepEqual([s.mmrSession[13], s.mmrSeries[13]], [{ start: 850, current: 841 }, [850, 841]])
})

test('a jump too big for one match is not pinned on it', () => {
  play(T + 30 * MIN)
  readMmr(11, 1200, T + 31 * MIN, true)
  assert.equal(getSession().history[0].mmrDelta, null)
  assert.equal(getSession().mmrSession[11].current, 1200)
})

test('a long break starts a new session', () => {
  touchSession(T + 60 * MIN)
  assert.equal(getSession().history.length, 4)
  touchSession(T + 24 * 60 * MIN)
  assert.equal(getSession().history.length, 0)
})
