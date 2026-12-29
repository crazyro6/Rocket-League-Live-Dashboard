import test from 'node:test'
import assert from 'node:assert/strict'

globalThis.document = { documentElement: {} }
globalThis.localStorage = { getItem: () => 'es', setItem() {} }
const { DEFAULT_OVERLAY, LAYERS, buildModel, isShown, newItem, pressKey } = await import('./overlayModel.js')

const off = { flipped: false, goal: false }

test('the small one stays until its shortcut hides it; the full one comes with goals or its shortcut', () => {
  for (const l of LAYERS) assert.equal(isShown(DEFAULT_OVERLAY[l].when, off), false) // de serie, nada mientras se juega
  assert.equal(isShown('always', off), true)
  const hidden = pressKey('always', off)
  assert.equal(isShown('always', hidden), false)
  assert.equal(isShown('always', { ...hidden, goal: true }), false) // un gol no lo saca
  assert.equal(isShown('always', pressKey('always', hidden)), true)

  assert.equal(isShown('goal', off), false)
  assert.equal(isShown('goal', { ...off, goal: true }), true)
  assert.deepEqual(pressKey('goal', { ...off, goal: true }), off) // se quita antes de reanudar
  assert.equal(isShown('goal', { ...pressKey('goal', off), goal: false }), true) // sacado a mano, se queda
  assert.deepEqual(pressKey('goal', pressKey('goal', off)), off)
  assert.equal(isShown('key', { ...off, goal: true }), false)
})

const player = (id, TeamNum, extra) => ({ Name: id, PrimaryId: `Epic|${id}|0`, TeamNum, Score: 10, Goals: 1, Assists: 0, Saves: 2, Shots: 3, ...extra })
const profile = { segments: [
  { type: 'playlist', attributes: { playlistId: 11 }, stats: { tier: { value: 16, metadata: { name: 'Champion I' } }, division: { metadata: { name: 'Division II' } }, rating: { value: 1015 } } },
  { type: 'overview', stats: { wins: { displayValue: '1284' }, goals: { displayValue: '3127' }, goalShotRatio: { displayValue: '44' } } },
] }
const data = {
  match: { Players: [player('rival', 0), player('yo', 1, { Boost: 40 }), player('amigo', 1), { ...player('bot', 0), PrimaryId: 'Unknown|0|0' }], Game: { Teams: [{ TeamNum: 0, Score: 1 }], TimeSeconds: 65 } },
  profiles: { 'Epic|yo|0': profile, 'Epic|rival|0': null }, me: 'Epic|yo|0', playlistId: 11, feed: [],
  session: { history: [{ result: 'W' }, { result: 'W' }, { result: 'L' }], mmrSession: { 11: { start: 1000, current: 1015 } }, mmrActivePlaylist: 11, mmrSeries: {} },
}
const players = (who, fields) => buildModel({ type: 'players', who, fields }, data)

test('players: who and what is chosen, my team first, boost only for my team', () => {
  const names = (who) => players(who, []).rows.map((r) => r.name)
  assert.deepEqual(names('all'), ['yo', 'amigo', 'rival', 'bot'])
  assert.deepEqual(names('me'), ['yo'])
  assert.deepEqual(names('team'), ['yo', 'amigo'])
  assert.deepEqual(names('rivals'), ['rival', 'bot'])

  const { columns, rows } = players('all', ['rank', 'mmr', 'career', 'stats', 'boost'])
  assert.deepEqual(rows[0].cells, ['1015', '1284', '3127', '44%', '10', '1', '0', '2', '3'])
  assert.equal(rows[0].icon, 16)
  assert.equal(rows[0].sub, 'Champion I · Div. II')
  assert.deepEqual(rows.map((r) => r.boost), [40, null, null, null])
  assert.deepEqual(rows.map((r) => r.sub).slice(1), ['…', 'Sin datos de rango', 'Bot'])
  assert.ok(rows.every((r) => r.cells.length === columns.length))
})

test('session: net MMR, record and streak; without a match only it remains', () => {
  const item = { type: 'session', fields: ['mmr', 'net', 'record', 'streak'] }
  const m = buildModel(item, data)
  assert.deepEqual([m.mmr, m.net, m.record, m.streak.sign], ['1015', { text: '+15', sign: 1 }, [2, 1], 1])
  const menu = { ...data, match: null }
  assert.equal(buildModel(item, menu).mmr, '1015')
  for (const type of ['players', 'score', 'feed']) assert.equal(buildModel(newItem(type), menu), null)
  assert.equal(buildModel(newItem('score'), data).clock, '1:05')
  assert.equal(buildModel(newItem('feed'), data), null) // sin eventos no ocupa sitio
})

test('every default element draws something', () => {
  for (const layer of ['small', 'full']) for (const item of DEFAULT_OVERLAY[layer].items) assert.ok(buildModel(item, data))
})
