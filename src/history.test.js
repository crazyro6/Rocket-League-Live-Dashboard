import test from 'node:test'
import assert from 'node:assert/strict'
import { filterSessions, matchTime, mmrPoints, playtime, summarize, ticks } from './history.js'

const at = (day, h, min = 0) => new Date(2026, 11, day, h, min).getTime()
const match = (start, minutes, extra) => ({ startedAt: start, endedAt: start + minutes * 60000, playlistId: 11, result: 'W', ...extra })
const sessions = [
  { id: 1, startedAt: at(1, 18), endedAt: at(1, 19), matches: [match(at(1, 18), 6, { mmr: 1010, mmrDelta: 10 }), match(at(1, 18, 30), 8, { result: 'L', playlistId: 10 })] },
  { id: 2, startedAt: at(3, 23, 50), endedAt: at(4, 0, 2), matches: [match(at(3, 23, 55), 7, { mmr: 1001, mmrDelta: -9, result: 'L' })] },
]

test('totals, and unknown MMR is not zero', () => {
  const s = summarize(sessions)
  assert.deepEqual([s.sessions, s.games, s.wins, s.losses, s.winRate, s.mmr, s.time], [2, 3, 1, 2, 33, 1, 21 * 60000])
  assert.equal(summarize([{ matches: [match(0, 5)] }]).mmr, null)
})

test('filters by mode and date, dropping sessions left without matches', () => {
  assert.deepEqual(filterSessions(sessions, { playlistId: 10 }).map((s) => [s.id, s.matches.length]), [[1, 1]])
  assert.deepEqual(filterSessions(sessions, { since: at(2, 0) }).map((s) => s.id), [2])
})

test('playtime keeps empty days and counts a match on the day it ended', () => {
  const { unit, buckets } = playtime(sessions, at(1, 12), at(5, 12))
  assert.equal(unit, 'day')
  assert.deepEqual(buckets.map((b) => b.games), [2, 0, 0, 1, 0])
})

test('a match across a PC sleep, or without a start, does not distort the time', () => {
  assert.equal(matchTime({ startedAt: at(1, 1), endedAt: at(1, 10) }), 30 * 60000)
  assert.equal(matchTime({ endedAt: at(1, 10) }), 0)
})

test('MMR points and round axis marks', () => {
  assert.deepEqual(mmrPoints(sessions).map((p) => [p.i, p.mmr]), [[0, 1010], [1, 1001]])
  assert.deepEqual(ticks(1001, 1048), [1000, 1020, 1040, 1060])
  assert.deepEqual(ticks(-12, 30), [-20, 0, 20, 40])
  assert.deepEqual(ticks(0, 0), [0])
})
