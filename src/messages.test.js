import test from 'node:test'
import assert from 'node:assert/strict'
import { extractMessages, relevantMessages } from './messages.js'

const msg = (Event, n) => JSON.stringify({ Event, Data: { n } })
const names = (list) => list.map((m) => { const { Event, Data } = JSON.parse(m); return `${Event}${Data.n}` })

test('keeps the last state before each event, in order, and drops unused events', () => {
  const out = relevantMessages([msg('UpdateState', 1), msg('BallHit', 1), msg('UpdateState', 2), msg('GoalScored', 1), msg('UpdateState', 3), msg('UpdateState', 4), msg('MatchEnded', 1), msg('MatchDestroyed', 1)])
  assert.deepEqual(names(out), ['UpdateState2', 'GoalScored1', 'UpdateState4', 'MatchEnded1', 'MatchDestroyed1'])
})

test('spaced JSON is recognized and unknown shapes pass through', () => {
  const spaced = '{\r\n  "Event": "BallHit",\r\n  "Data": {}\r\n}'
  assert.deepEqual(relevantMessages([spaced, '{"Data":{},"Event":"UpdateState"}']), ['{"Data":{},"Event":"UpdateState"}'])
})

test('a message split across chunks is held until complete', () => {
  const a = msg('UpdateState', 1); const b = msg('GoalScored', 1)
  const first = extractMessages(a + b.slice(0, 10))
  assert.deepEqual(first.messages, [a])
  assert.deepEqual(extractMessages(first.remaining + b.slice(10)).messages, [b])
})
