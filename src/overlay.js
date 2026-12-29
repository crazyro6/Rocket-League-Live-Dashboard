// El overlay de verdad: junta los datos, decide qué sale y manda a Rust (overlay.rs) solo los
// elementos que han cambiado, ya dibujados. App.jsx le da los datos y le avisa de los goles.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getSettings } from './settings.js'
import { getSession, onSessionChange } from './session.js'
import { LAYERS, buildModel, isShown, pressKey } from './overlayModel.js'
import { drawElement } from './overlayDraw.js'

// Si uno fijo se esconde con su combinación, sigue escondido la próxima vez.
const offKey = (layer) => `rl-overlay-off-${layer}`

const data = { match: null, profiles: {}, me: '', playlistId: 11, feed: [] }
const state = { small: { flipped: false, goal: false }, full: { flipped: false, goal: false } }
let game = null // { w, h } con el juego delante; si no, null
const sent = new Map() // id → lo último que se mandó de cada elemento en pantalla
let canvas = null
let working = false
let dirty = false

export function feedOverlay(patch) {
  Object.assign(data, patch)
  refreshOverlay()
}

// Gol: sale el completo. Al reanudarse el juego (o acabar la partida) se va.
export function overlayGoal(goal) {
  for (const layer of LAYERS) state[layer] = { ...state[layer], goal }
  refreshOverlay()
}

function onKey(layer) {
  const { when } = getSettings().overlay[layer]
  state[layer] = pressKey(when, state[layer])
  if (when === 'always') try { localStorage.setItem(offKey(layer), state[layer].flipped ? '1' : '') } catch { /* lleno */ }
  refreshOverlay()
}

export async function startOverlay() {
  for (const layer of LAYERS) if (getSettings().overlay[layer].when === 'always') state[layer].flipped = localStorage.getItem(offKey(layer)) === '1'
  onSessionChange(refreshOverlay)
  await listen('overlay-key', (e) => onKey(LAYERS[e.payload]))
  await listen('overlay-game', (e) => { game = e.payload; refreshOverlay() })
  game = await invoke('overlay_game')
  refreshOverlay()
}

// Al cambiar cuándo sale uno, lo que se hubiera pulsado antes ya no vale.
export function resetLayer(layer) {
  state[layer] = { flipped: false, goal: false }
  localStorage.removeItem(offKey(layer))
}

export async function refreshOverlay() {
  dirty = true
  if (working) return
  working = true
  try {
    while (dirty) {
      dirty = false
      await paint()
    }
  } catch (err) {
    console.warn('overlay:', err)
  } finally {
    working = false
  }
}

async function paint() {
  const overlay = getSettings().overlay
  // Sin el juego delante, Rust ya lo tiene todo escondido.
  if (overlay.on && !game) return
  const height = game?.h // puede cambiar mientras se dibuja
  const ids = []
  if (overlay.on && (data.match || overlay.menus)) {
    const now = { ...data, session: getSession() }
    for (const layer of LAYERS) {
      const { when, items } = overlay[layer]
      if (!isShown(when, state[layer])) continue
      for (const item of items) {
        const model = buildModel(item, now)
        if (!model) continue
        ids.push(item.id)
        const { x, y, size, bg } = item
        const key = JSON.stringify([model, x, y, size, bg, height])
        if (sent.get(item.id) === key) continue
        canvas ||= new OffscreenCanvas(1, 1)
        await drawElement(canvas, model, { bg, k: size * height / 1080 })
        const image = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height)
        await invoke('overlay_paint', new Uint8Array(image.data.buffer), { headers: { overlay: [item.id, x, y, canvas.width].join() } })
        sent.set(item.id, key)
      }
    }
  }
  const gone = [...sent.keys()].filter((id) => !ids.includes(id))
  if (!gone.length) return
  gone.forEach((id) => sent.delete(id))
  await invoke('overlay_keep', { ids })
}
