// node --test
import test from 'node:test'
import assert from 'node:assert/strict'

const store = new Map()
globalThis.localStorage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, String(v)), removeItem: (k) => store.delete(k) }
globalThis.document = { documentElement: {} }
globalThis.window = { __TAURI_INTERNALS__: { invoke: async () => null } }
const { settingsToExport, settingsToImport } = await import('./backup.js')
const { cleanSettings, getSettings, setSetting, setSettings } = await import('./settings.js')
const { DEFAULT_OVERLAY, newItem } = await import('./overlayModel.js')
const { getLang, setLang } = await import('./i18n.js')
const { chooseMe, getChosenMe } = await import('./live.js')
const { getChosenPlayer, setChosenPlayer } = await import('./profile.js')

const mine = { ...DEFAULT_OVERLAY, on: true, small: { when: 'key', key: { modifiers: 2, vk: 75, label: 'Ctrl + K' }, items: [{ ...newItem('feed'), x: 0.25, size: 2 }] } }
const file = () => JSON.parse(JSON.stringify(settingsToExport()))

test('en otro PC todo queda como en el primero, menos lo que es de cada PC', () => {
  setLang('es')
  setSettings({ overlay: mine, showFeed: false, idleHours: 6, statsPort: 50000 })
  chooseMe('Epic|yo|0')
  setChosenPlayer({ primaryId: 'Steam|765|0', name: 'Yo', platform: 'Steam' })
  store.set('rl-prime-token', 'secreto')
  const saved = file()
  assert.ok(!JSON.stringify(saved).includes('secreto') && !('statsPort' in saved.app))
  assert.equal(settingsToImport(saved), null) // ya están puestos

  setLang('en')
  setSettings({ ...cleanSettings({}), statsPort: 49999 })
  chooseMe('Epic|otro|0')
  setChosenPlayer(null)
  settingsToImport(saved)()
  assert.deepEqual(getSettings(), cleanSettings({ overlay: mine, showFeed: false, idleHours: 6, statsPort: 49999 }))
  assert.deepEqual([getLang(), getChosenMe(), getChosenPlayer()], ['es', 'Epic|yo|0', { primaryId: 'Steam|765|0', name: 'Yo', platform: 'Steam' }])
  assert.deepEqual(JSON.parse(store.get('rl-settings')).overlay, mine) // y sigue ahí al volver a abrir
})

test('una copia sin ajustes, o con cosas raras, no toca los que hay', () => {
  const before = file()
  for (const odd of [undefined, null, 'x', [], {}, { lang: 'constructor', me: '../x', player: { primaryId: 'Epic|a|0' }, app: { statsPort: 1 } }]) assert.equal(settingsToImport(odd), null)
  assert.deepEqual(file(), before)
})

test('el overlay personalizado sobrevive a lo que cambie entre versiones', () => {
  // De la 0.6.0: sin inMenus, y con una opción que ya no existe.
  const old = { on: true, menus: true, small: mine.small, full: mine.full }
  assert.deepEqual(cleanSettings({ overlay: old }).overlay, { ...mine, inMenus: true })
  // Lo que no se entienda se quita, sin llevarse el resto.
  const odd = { ...mine, full: { when: 'nunca', key: { vk: 'P' }, items: [null, { type: 'radar', x: 0, y: 0, size: 1, bg: 0 }, { ...mine.small.items[0], who: 'nadie', fields: ['radar'], size: 99 }] } }
  const clean = cleanSettings({ overlay: odd }).overlay
  assert.deepEqual(clean.small, mine.small)
  assert.deepEqual(clean.full, { when: 'goal', key: DEFAULT_OVERLAY.full.key, items: [{ ...mine.small.items[0], who: 'all', size: 3 }] })
  setSetting('overlay', { ...mine, small: { ...mine.small, items: [] } }) // quitarlo todo también es personalizar
  assert.deepEqual(cleanSettings(getSettings()).overlay.small.items, [])
})
