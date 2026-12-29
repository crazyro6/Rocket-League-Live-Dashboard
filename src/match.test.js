import test from 'node:test'
import assert from 'node:assert/strict'
import { isMmrOld } from './match.js'

const MIN = 60_000
const played = (playlistId, endedAt, more) => ({ playlistId, endedAt, result: 'W', mmrDelta: null, ...more })

test('un MMR es viejo mientras falte el cambio de la última partida de su modo', () => {
  const now = 100 * MIN
  assert.equal(isMmrOld([], 11, now), false)
  assert.equal(isMmrOld([played(11, now - MIN)], 11, now), true)
  assert.equal(isMmrOld([played(11, now - MIN, { mmrDelta: 9 })], 11, now), false)
  assert.equal(isMmrOld([played(11, now - 10 * MIN)], 11, now), false) // casual: ya no va a llegar
  assert.equal(isMmrOld([played(11, now - MIN)], 10, now), false)
  // Falta el de una anterior, pero ya hay uno posterior.
  assert.equal(isMmrOld([played(11, now - MIN, { mmrDelta: 9 }), played(11, now - 8 * MIN)], 11, now), false)
  // Se ha pasado a otro modo antes de que llegara.
  assert.equal(isMmrOld([played(10, now - MIN, { mmrDelta: 9 }), played(11, now - 8 * MIN)], 11, now), true)
})
