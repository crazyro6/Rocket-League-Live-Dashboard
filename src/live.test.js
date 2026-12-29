// node --test
import test from 'node:test'
import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'

// Tauri simulado: se apunta lo que se le pide a Rust, y se guarda el canal por el que contesta.
const CORE = 'data:text/javascript,export const invoke = (...a) => globalThis.tauri(...a); export class Channel {}'
registerHooks({ resolve: (spec, ctx, next) => (spec === '@tauri-apps/api/core' ? { url: CORE, shortCircuit: true } : next(spec, ctx)) })
const store = new Map([['rl-session-v1', '{"startedAt":5,"history":[]}'], ['rl-last-me', 'Epic|abc|0'], ['rl-me-primary-id', 'Epic|yo|0']])
globalThis.localStorage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v), removeItem: (k) => store.delete(k) }
globalThis.document = { documentElement: {}, addEventListener() {} }
const asked = []
globalThis.tauri = async (command, args) => { asked.push([command, args]); return null }
const { chooseMe, forgetMe, getLive, onPatch, pushLivePrefs, startLive } = await import('./live.js')
const { getMe } = await import('./ranks.js')

test('the first time, Rust gets the session this window used to keep', async () => {
  await startLive()
  const [command, { old }] = asked[0]
  assert.deepEqual([command, old], ['attach', { session: { startedAt: 5, history: [] }, me: { primaryId: 'Epic|abc|0', name: '' } }])
  assert.equal(store.has('rl-session-v1'), false)
  await startLive()
  assert.equal(asked.length, 1) // una sola vez
})

test('each message changes only what it brings', () => {
  const { onPatch: channel } = asked[0][1]
  const seen = []
  onPatch((patch) => seen.push(Object.keys(patch).join()))
  channel.onmessage({ connected: true, me: { primaryId: 'Epic|abc|0', name: 'Yo' } })
  const { profiles } = getLive()
  channel.onmessage({ goal: true, state: { Players: [] } })
  assert.deepEqual([getLive().connected, getLive().me.name, getLive().profiles === profiles, seen], [true, 'Yo', true, ['connected,me', 'goal,state']])
  assert.deepEqual(getMe(), { primaryId: 'Epic|abc|0', name: 'Yo' })
  channel.onmessage({ me: { primaryId: 'Unknown|0|0', name: 'Bot' } })
  assert.equal(getMe().name, 'Yo')
})

test('choosing and forgetting who you are', async () => {
  asked.length = 0
  await pushLivePrefs()
  chooseMe('Epic|otro|0')
  forgetMe()
  await pushLivePrefs()
  assert.deepEqual(asked.map(([, { action }]) => action.me ?? action.do), ['Epic|yo|0', 'Epic|otro|0', 'forgetMe', ''])
  assert.equal(store.has('rl-me-primary-id'), false)
})
