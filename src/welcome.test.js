import test from 'node:test'
import assert from 'node:assert/strict'

const store = new Map()
globalThis.localStorage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v), removeItem: (k) => store.delete(k) }
// Cada importación es una ventana nueva.
let n = 0
const open = () => import(`./welcome.js?${n++}`)

test('sale la primera vez y sigue por donde iba hasta terminarla', async () => {
  store.clear()
  const first = await open()
  assert.equal(first.getWelcomeStep(), 'lang')
  first.goToStep('player')
  store.set('rl-profile-player', '{}') // lo que se guarda durante la guía no la corta
  const second = await open()
  assert.equal(second.getWelcomeStep(), 'player')
  second.closeWelcome()
  assert.equal((await open()).getWelcomeStep(), null)
})

test('quien ya usaba la app no la ve, ni aunque borre sus ajustes', async () => {
  store.clear()
  store.set('rl-last-me', 'Epic|a|0')
  assert.equal((await open()).getWelcomeStep(), null)
  store.delete('rl-last-me')
  assert.equal((await open()).getWelcomeStep(), null)
})

test('elegir idioma y cerrar no cuenta como haberla usado', async () => {
  store.clear()
  await open()
  store.set('rl-lang', 'en')
  assert.equal((await open()).getWelcomeStep(), 'lang')
})
