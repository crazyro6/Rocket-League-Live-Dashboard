// node --test
import test from 'node:test'
import assert from 'node:assert/strict'
import { clientKey, createRanks } from './index.js'

const TOKEN = 'secret-token'
const MIN = 60 * 1000
const skills = [200, { Result: { Skills: [{ Playlist: 11, Tier: 16, Division: 2, MMR: 51.75 }] } }]

// Un servidor de verdad con Prime simulado. routes: servicio -> [estado, cuerpo] o función.
async function start(t, routes) {
  t.mock.timers.enable({ apis: ['Date'], now: Date.now() })
  const log = []
  t.mock.method(console, 'error', (line) => log.push(line))
  t.mock.method(console, 'warn', (line) => log.push(line))
  const calls = []
  const prime = async (url, opts) => {
    const service = new URL(url).pathname.slice(1)
    calls.push(service)
    assert.equal(opts.headers.Authorization, `Bearer ${TOKEN}`)
    const route = routes[service] ?? [500, {}]
    const [status, body] = typeof route === 'function' ? await route(JSON.parse(opts.body)) : route
    return new Response(JSON.stringify(body), { status })
  }
  const ranks = createRanks({ token: TOKEN, fetch: prime })
  await new Promise((r) => ranks.server.listen(0, '127.0.0.1', r))
  t.after(() => ranks.server.close())
  const get = async (path, { ip = '1.1.1.1', ...opts } = {}) => {
    const res = await fetch(`http://127.0.0.1:${ranks.server.address().port}${path}`, { headers: { 'x-client-ip': ip }, ...opts })
    const text = await res.text()
    assert.ok(!text.includes(TOKEN))
    return { status: res.status, body: JSON.parse(text) }
  }
  const lookups = () => calls.filter((s) => s === 'Skills/GetPlayerSkill').length
  return { get, calls, lookups, log, tick: (ms) => t.mock.timers.tick(ms), ...ranks }
}

test('answers a rank, caches it, and lets fresh through every 30 s', async (t) => {
  const { get, lookups, tick } = await start(t, { 'Skills/GetPlayerSkill': skills })
  const { status, body } = await get('/rank?id=Epic|a1|0&name=x')
  assert.equal(status, 200)
  assert.equal(body.segments[0].stats.rating.value, 1135)
  await get('/rank?id=Epic|a1|0&name=x&fresh=1')
  assert.equal(lookups(), 1)
  tick(31 * 1000)
  await get('/rank?id=Epic|a1|0&name=x')
  assert.equal(lookups(), 1)
  await get('/rank?id=Epic|a1|0&name=x&fresh=1')
  assert.equal(lookups(), 2)
  tick(16 * MIN)
  await get('/rank?id=Epic|a1|0&name=x')
  assert.equal(lookups(), 3)
})

test('several requests for the same player are one lookup', async (t) => {
  const { get, lookups } = await start(t, { 'Skills/GetPlayerSkill': async () => { await new Promise((r) => setTimeout(r, 50)); return skills } })
  const all = await Promise.all([1, 2, 3].map(() => get('/rank?id=Epic|b1|0')))
  assert.deepEqual(all.map((r) => r.status), [200, 200, 200])
  assert.equal(lookups(), 1)
})

test('only valid players and only these routes reach Prime', async (t) => {
  const { get, calls } = await start(t, {})
  const bad = ['', '?id=Epic', '?id=Epic|a/../b|0', '?id=Epic|a|0|0', `?id=Epic|${'a'.repeat(65)}|0`, '?id=Steam|1|0',
    '?id=Unknown|1|0&name=x', `?id=Epic|a|0&name=${'x'.repeat(65)}`, '?id=Epic|a|0&name=a%0Ab']
  for (const q of bad) assert.equal((await get(`/rank${q}`)).status, 400, q)
  assert.deepEqual(await get('/Bans/BanSelf'), { status: 404, body: { error: 'not found' } })
  assert.equal((await get('/rank?id=Epic|a|0', { method: 'POST' })).status, 405)
  assert.equal((await get('//')).status, 400)
  assert.equal(calls.length, 0)
})

test('not found is remembered, but not for the right name', async (t) => {
  const user = { AccountID: 'right', LinkedAccounts: [{ IdentityProvider: 'Steam', AccountID: '7' }] }
  const { get, lookups } = await start(t, {
    'Resolver/SearchUsers': ({ SearchTerm }) => [200, { Result: { Users: SearchTerm === 'good' ? [user] : [] } }],
    'Skills/GetPlayerSkill': ({ PlayerID }) => (PlayerID === 'Epic|right|0' ? skills : [200, { Result: { Skills: [] } }]),
  })
  for (let i = 0; i < 2; i++) assert.deepEqual(await get('/rank?id=Steam|7|0&name=wrong'), { status: 404, body: { error: 'player not found' } })
  assert.equal(lookups(), 1)
  assert.equal((await get('/rank?id=Steam|7|0&name=good')).status, 200)
})

test('full profile by id or by name, cached apart from the rank', async (t) => {
  const { get, calls } = await start(t, {
    'Skills/GetPlayerSkill': skills,
    'Resolver/ResolveUser': ({ User }) => [200, User === 'Fulano' ? { Result: { AccountID: 'h1' } } : { Error: { Type: 'InvalidPlayer' } }],
    'Players/GetFullProfile': [200, { Result: { PlayerData: { PlayerName: 'Fulano' } } }],
  })
  const { status, body } = await get('/rank?full=1&platform=Epic&name=Fulano')
  assert.deepEqual([status, body.playerId, body.name], [200, 'Epic|h1|0', 'Fulano'])
  const spent = calls.length
  await get('/rank?full=1&platform=Epic&name=FULANO')
  assert.equal(calls.length, spent)
  assert.ok((await get('/rank?id=Epic|h1|0')).body.segments)
  assert.equal((await get('/rank?id=Epic|h1|0&full=1')).body.name, 'Fulano')
  assert.equal((await get('/rank?full=1&platform=Epic&name=otro')).status, 404)
  for (const q of ['full=1&platform=Switch&name=x', 'full=1&platform=Epic', 'platform=Epic&name=x', 'full=1&name=x']) assert.equal((await get(`/rank?${q}`)).status, 400, q)
})

test('a refused token pauses Prime and never shows why to the client', async (t) => {
  const { get, lookups, log, tick } = await start(t, { 'Skills/GetPlayerSkill': [403, { Error: { Type: 'AccessExpired' } }] })
  for (const id of ['c1', 'c2']) assert.deepEqual(await get(`/rank?id=Epic|${id}|0`), { status: 503, body: { error: 'unavailable' } })
  assert.equal(lookups(), 1)
  const health = await get('/health')
  assert.deepEqual([health.status, health.body.lastError], [503, 'AccessExpired'])
  assert.ok(!log.join().includes(TOKEN) && !log.join().includes('c1'))
  tick(6 * MIN)
  await get('/rank?id=Epic|c1|0')
  assert.equal(lookups(), 2)
})

test('a single Prime failure is about that player; several in a row are an outage', async (t) => {
  let down = true
  const { get } = await start(t, { 'Skills/GetPlayerSkill': () => (down ? [500, {}] : skills) })
  const codes = async (n) => { const all = []; for (let i = 0; i < n; i++) all.push((await get('/rank?id=Epic|g1|0')).status); return all }
  assert.deepEqual(await codes(6), [502, 502, 502, 502, 503, 503])
  down = false
  assert.deepEqual(await codes(1), [200])
})

test('limits per IP and in total, for one minute', async (t) => {
  const { get, calls, tick } = await start(t, { 'Skills/GetPlayerSkill': skills })
  for (let i = 0; i < 60; i++) assert.equal((await get('/rank?id=Epic|d1|0')).status, 200)
  assert.equal((await get('/rank?id=Epic|d1|0')).status, 429)
  assert.equal((await get('/rank?id=Epic|d1|0', { ip: '2.2.2.2' })).status, 200)
  let i = 0
  while ((await get(`/rank?id=Epic|e${i}|0`, { ip: `3.3.3.${i}` })).status === 200) i++
  assert.ok(calls.length >= 120 && calls.length < 125, `${calls.length}`)
  assert.equal((await get('/rank?id=Epic|d1|0', { ip: '2.2.2.2' })).status, 200) // lo guardado sigue saliendo
  tick(MIN)
  assert.equal((await get('/rank?id=Epic|f1|0')).status, 200)
})

test('health spends nothing and knows when the token expires', async (t) => {
  const { get, calls, checkToken } = await start(t, {
    'Authorizations/GetAuthorizationInfo': [200, { Result: { ExpiresAt: '2027-01-20T00:00:00Z' } }],
    'Client/GetClient': [200, { Result: { Client: { PlayerID: 'Epic|second|0' } } }],
  })
  assert.equal((await checkToken()).account, 'Epic|second|0')
  const spent = calls.length
  assert.deepEqual(await get('/health'), { status: 200, body: { ok: true, expiresAt: '2027-01-20T00:00:00Z', lastError: null } })
  assert.equal(calls.length, spent)
})

test('an IPv6 home counts as one client', () => {
  assert.equal(clientKey('2001:db8:1:2:aaaa::1'), clientKey('2001:db8:1:2:bbbb:0:0:2'))
  assert.equal(clientKey('1.2.3.4'), '1.2.3.4')
})
