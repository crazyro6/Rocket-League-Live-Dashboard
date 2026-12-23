// node --test
import test from 'node:test'
import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'

// Tauri simulado: el servidor de rangos por HTTP y tracker.gg por el curl de Rust.
const fake = (name) => `data:text/javascript,export const ${name} = (...a) => globalThis.tauri.${name}(...a)`
const MODULES = { '@tauri-apps/plugin-http': fake('fetch'), '@tauri-apps/api/core': fake('invoke') }
registerHooks({ resolve: (spec, ctx, next) => (MODULES[spec] ? { url: MODULES[spec], shortCircuit: true } : next(spec, ctx)) })
const store = new Map()
globalThis.localStorage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v), removeItem: (k) => store.delete(k) }
const { getMmrSource, lookupProfile, lookupRanks, rememberMe, setPrimeToken } = await import('./ranks.js')

const me = { platform: 'epic', identifier: 'Yo Mismo', primaryId: 'Epic|abc|0', name: 'Yo Mismo' }
let urls
const serve = (status, body) => {
  urls = []
  globalThis.tauri = {
    fetch: async (url) => { urls.push(url); return new Response(body, { status }) },
    invoke: async (_, { url }) => { urls.push(url); return '{"data":{"segments":["tracker"]}}\n__HTTP_STATUS__:200' },
  }
}

test('without a token, ranks come from the server', async () => {
  serve(200, '{"segments":["server"]}')
  assert.deepEqual(await lookupRanks({ ...me, fresh: true }), { data: { segments: ['server'] }, cache: 'server' })
  assert.deepEqual(urls, ['https://roypara.com/api/rank?id=Epic%7Cabc%7C0&name=Yo+Mismo&fresh=1'])
})

test('one player failing never sends everyone to tracker.gg', async () => {
  for (const [status, error, seen] of [[404, 'player not found', 404], [400, 'invalid player', 404], [502, 'unavailable', 502]]) {
    serve(status, JSON.stringify({ error }))
    await assert.rejects(lookupRanks(me), { status: seen })
    assert.equal(urls.length, 1)
  }
  serve(200, '{"segments":["server"]}') // y no se da el servidor por caído
  assert.equal((await lookupRanks(me)).cache, 'server')
})

test('your MMR with the window closed: server, own token, and data from 0.3.1', async () => {
  await rememberMe({ primaryId: 'Steam|7|0', name: 'Yo' })
  assert.deepEqual(getMmrSource(), { kind: 'server', url: 'https://roypara.com/api/rank?id=Steam%7C7%7C0&name=Yo&fresh=1' })
  store.set('rl-mmr-source', '{"playerId":"Epic|abc|0","url":"https://api.tracker.gg/x"}')
  assert.match(getMmrSource().url, /^https:\/\/roypara\.com\/api\/rank\?id=Epic%7Cabc%7C0&/)
  setPrimeToken('t')
  assert.deepEqual(getMmrSource(), { kind: 'prime', token: 't', playerId: 'Epic|abc|0' })
  setPrimeToken('')
})

test('the full profile asks by id or by name, and says so when it fails', async () => {
  serve(200, '{"name":"Yo"}')
  assert.equal((await lookupProfile(me)).name, 'Yo')
  await lookupProfile({ platform: 'Steam', name: 'Yo' }, true)
  assert.deepEqual(urls, ['https://roypara.com/api/rank?full=1&name=Yo+Mismo&id=Epic%7Cabc%7C0', 'https://roypara.com/api/rank?full=1&name=Yo&platform=Steam&fresh=1'])
  serve(503, '{"error":"offline"}')
  await assert.rejects(lookupProfile(me), { status: 503 })
  assert.equal(urls.length, 1)
})

// El último: deja el servidor marcado como caído durante un minuto.
test('if the server is down, tracker.gg answers and the server gets a rest', async () => {
  serve(503, '<html>')
  assert.equal((await lookupRanks(me)).data.segments[0], 'tracker')
  assert.equal(urls.length, 2)
  await lookupRanks({ ...me, identifier: 'tercero' })
  assert.equal(urls.filter((u) => u.includes('roypara.com')).length, 1)
})
