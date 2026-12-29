// node --test
import test from 'node:test'
import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'

const app = 'data:text/javascript,export const getVersion = async () => "0.4.1"'
const core = 'data:text/javascript,export class Channel {}; export const invoke = () => {}'
const mocks = { '@tauri-apps/api/app': app, '@tauri-apps/api/core': core }
registerHooks({ resolve: (spec, ctx, next) => (mocks[spec] ? { url: mocks[spec], shortCircuit: true } : next(spec, ctx)) })
const store = new Map()
globalThis.localStorage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v) }
const { available, checkForUpdate, checkOnOpen, dismissUpdate, isNewer } = await import('./updates.js')

let asked = 0
const release = (tag, status = 200) => { globalThis.fetch = async () => { asked++; return new Response(JSON.stringify({ tag_name: tag }), { status }) } }

test('compares versions by number, not as text', () => {
  assert.ok(isNewer('0.10.0', '0.9.9') && isNewer('1.0.0', '0.99.99') && isNewer('0.4.2', '0.4.1'))
  assert.ok(!isNewer('0.4.1', '0.4.1') && !isNewer('0.3.9', '0.4.0'))
})

test('announces a new version, asks GitHub twice a day at most, and "not now" is per version', async (t) => {
  t.mock.timers.enable({ apis: ['Date'], now: Date.now() })
  release('v0.5.0')
  await checkOnOpen()
  await checkOnOpen()
  assert.deepEqual([available(), asked], ['0.5.0', 1])
  dismissUpdate()
  await checkOnOpen()
  assert.equal(available(), '')
  assert.equal(await checkForUpdate(), '0.5.0') // a mano sí se dice
  t.mock.timers.tick(13 * 60 * 60 * 1000)
  await checkOnOpen()
  assert.equal(available(), '') // la misma, descartada
  release('v0.6.0')
  t.mock.timers.tick(13 * 60 * 60 * 1000)
  await checkOnOpen()
  assert.equal(available(), '0.6.0')
})

test('the latest version, an odd tag or no connection announce nothing', async () => {
  release('v0.4.1')
  assert.equal(await checkForUpdate(), '')
  assert.equal(available(), '')
  for (const [tag, status] of [['nightly', 200], ['v0.5.0', 403]]) {
    release(tag, status)
    await assert.rejects(checkForUpdate())
  }
  store.clear()
  await checkOnOpen()
  assert.equal(available(), '')
})
