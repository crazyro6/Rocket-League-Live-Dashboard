// node --test
import test from 'node:test'
import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'

// Tauri simulado: solo se apunta lo que se le pide a Rust.
const CORE = 'data:text/javascript,export const invoke = (...a) => globalThis.tauri(...a)'
registerHooks({ resolve: (spec, ctx, next) => (spec === '@tauri-apps/api/core' ? { url: CORE, shortCircuit: true } : next(spec, ctx)) })
const store = new Map()
globalThis.localStorage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v), removeItem: (k) => store.delete(k) }
const { getMe, lookupProfile, rememberMe, setPrimeToken } = await import('./ranks.js')

let asked
globalThis.tauri = async (command, args) => { asked = [command, args]; return null }

test('Rust gets the player and the token, if there is one', async () => {
  await lookupProfile({ primaryId: 'Epic|abc|0', name: 'Yo' }, true)
  assert.deepEqual(asked, ['rank_profile', { token: '', player: { primaryId: 'Epic|abc|0', platform: undefined, name: 'Yo' }, fresh: true }])
  setPrimeToken('t')
  await lookupProfile({ platform: 'Steam', name: 'Yo' })
  assert.deepEqual(asked, ['rank_profile', { token: 't', player: { primaryId: undefined, platform: 'Steam', name: 'Yo' }, fresh: false }])
  setPrimeToken('')
})

test('who you are is remembered, also from 0.3.1', () => {
  assert.equal(getMe(), null)
  rememberMe({ primaryId: 'Steam|7|0', name: 'Yo' })
  assert.deepEqual(getMe(), { primaryId: 'Steam|7|0', name: 'Yo' })
  store.set('rl-mmr-source', '{"playerId":"Epic|abc|0"}')
  assert.deepEqual(getMe(), { primaryId: 'Epic|abc|0', name: '' })
})
