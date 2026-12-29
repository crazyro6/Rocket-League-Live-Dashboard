// node --test
import test from 'node:test'
import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'

// Tauri simulado: solo se apunta lo que se le pide a Rust.
const CORE = 'data:text/javascript,export const invoke = (...a) => globalThis.tauri(...a)'
registerHooks({ resolve: (spec, ctx, next) => (spec === '@tauri-apps/api/core' ? { url: CORE, shortCircuit: true } : next(spec, ctx)) })
const store = new Map()
globalThis.localStorage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v), removeItem: (k) => store.delete(k) }
const { getMe, getMmrSource, lookupProfile, lookupRanks, rememberMe, setPrimeToken } = await import('./ranks.js')

let asked
globalThis.tauri = async (command, args) => { asked = [command, args]; return 'Epic|found|0' }

test('Rust gets the player and the token, if there is one', async () => {
  const me = { platform: 'epic', identifier: 'Yo', primaryId: 'Epic|abc|0', name: 'Yo' }
  await lookupRanks({ ...me, fresh: true })
  assert.deepEqual(asked, ['rank_lookup', { token: '', player: me, fresh: true }])
  setPrimeToken('t')
  await lookupProfile({ platform: 'Steam', name: 'Yo' })
  assert.deepEqual(asked, ['rank_profile', { token: 't', player: { primaryId: undefined, platform: 'Steam', name: 'Yo' }, fresh: false }])
  setPrimeToken('')
})

test('your MMR with the window closed: server, own token, and data from 0.3.1', async () => {
  await rememberMe({ primaryId: 'Steam|7|0', name: 'Yo' })
  assert.deepEqual(getMmrSource(), { kind: 'server', primaryId: 'Steam|7|0', name: 'Yo' })
  assert.deepEqual(getMe(), { primaryId: 'Steam|7|0', name: 'Yo' })
  setPrimeToken('t')
  await rememberMe({ primaryId: 'Steam|7|0', name: 'Yo' })
  assert.deepEqual(getMmrSource(), { kind: 'prime', token: 't', playerId: 'Epic|found|0' })
  setPrimeToken('')
  store.set('rl-mmr-source', '{"playerId":"Epic|abc|0"}')
  assert.deepEqual(getMmrSource(), { kind: 'server', primaryId: 'Epic|abc|0', name: '' })
})
