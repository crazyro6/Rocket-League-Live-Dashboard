// La partida, la sesión y el historial. Los lleva Rust (core/), haya ventana o no; aquí está lo
// último que ha mandado, para pintarlo, y lo que se le puede pedir.
import { useSyncExternalStore } from 'react'
import { Channel, invoke } from '@tauri-apps/api/core'
import { DEMO } from './demo.js'
import { isBotId } from './match.js'
import { getSettings } from './settings.js'
import { getMe, rememberMe } from './ranks.js'

// Mismos nombres que en Rust (Patch, en core/src/lib.rs), que solo manda lo que cambia.
let live = {
  connected: false,
  state: null, // el último estado del juego, tal cual
  game: { number: 0, live: false, playlist: null }, // live: jugando, y sin decidir
  me: { primaryId: '', name: '' },
  profiles: {}, // null = no hay tal jugador
  feed: [],
  session: null, // partidas: la más reciente primero
  history: { sessions: [], ready: false, error: '' }, // sesiones: de la más antigua a la más nueva
  source: { limitedUntil: 0, primeError: '' },
  log: [],
}
// Para no repintar la partida en cada estado cuando nadie la ve.
let painted = null
const subs = new Set()
const notify = () => subs.forEach((f) => f())

export const getLive = () => live
const subscribe = (cb) => { subs.add(cb); return () => subs.delete(cb) }
export const useLive = (key) => useSyncExternalStore(subscribe, () => (key === 'state' ? painted : live[key]))

const paint = () => { if (!document.hidden) painted = live.state }

export function apply(patch) {
  live = { ...live, ...patch }
  paint()
  if (patch.me && !DEMO && !isBotId(patch.me.primaryId)) rememberMe(patch.me)
  notify()
}

// Lo que se pide va en orden, de uno en uno.
let last = Promise.resolve()
const inOrder = (ask) => (last = last.catch(() => {}).then(ask))
const act = (action) => (DEMO ? play(action) : inOrder(() => invoke('act', { action })))

export const resetSession = (feed = false) => act({ do: 'reset', feed })
export const deleteSession = (id) => act({ do: 'delete', id })
// El modo que se mira en esa partida, para que el overlay enseñe el mismo; null, el detectado.
export const pickPlaylist = (number, playlist) => act({ do: 'pick', number, playlist })
// La copia de seguridad: el historial, los favoritos (profile.js) y los ajustes (backup.js).
export const exportBackup = (favorites, settings) => act({ do: 'export', favorites, settings })
export const importBackup = (text) => act({ do: 'import', text }) // -> { added, favorites, settings }

// --- Quién eres ---
// «Soy yo», elegido a mano: manda sobre lo que se detecte.
const CHOSEN_KEY = 'rl-me-primary-id'
let chosen = ''
try { if (!DEMO) chosen = localStorage.getItem(CHOSEN_KEY) || '' } catch { /* sin almacenamiento */ }
export const pushLivePrefs = () => act({ do: 'prefs', me: chosen, idleHours: getSettings().idleHours })
export const getChosenMe = () => chosen
export function chooseMe(primaryId) {
  if (!primaryId) return
  chosen = primaryId
  try { if (!DEMO) localStorage.setItem(CHOSEN_KEY, primaryId) } catch { /* lleno */ }
  pushLivePrefs()
}
export function forgetMe() {
  chosen = ''
  if (!DEMO) for (const key of [CHOSEN_KEY, 'rl-last-me']) localStorage.removeItem(key)
  act({ do: 'forgetMe' })
}

// --- Conectar con Rust ---
// Hasta la 0.6.0 la sesión en curso se guardaba aquí: la primera vez se le pasa a Rust.
const OLD_SESSION = 'rl-session-v1'
function oldData() {
  let session = null
  try { session = JSON.parse(localStorage.getItem(OLD_SESSION)) } catch { /* corrupta */ }
  return { session, me: getMe() || { primaryId: localStorage.getItem('rl-last-me') || '', name: '' } }
}

let started = null
export const startLive = () => (started ||= DEMO ? startDemo() : attach())

async function attach() {
  document.addEventListener('visibilitychange', () => { paint(); notify() })
  const onPatch = new Channel()
  onPatch.onmessage = apply
  await invoke('attach', { onPatch, old: oldData() })
  localStorage.removeItem(OLD_SESSION)
}

// --- Demo ---
// Rust contesta a cada petición con lo que ha cambiado; el tiempo lo marca la ventana.
const play = (request) => inOrder(async () => {
  const { patch, reply } = await invoke('demo', { request, now: Date.now() })
  apply(patch)
  return reply
})
async function startDemo() {
  await play({ do: 'start', today: new Date().setHours(0, 0, 0, 0), size: 4, web: false })
  setInterval(() => play({ do: 'tick' }), 250)
}
// size: jugadores en total. team: 0 azul, 1 naranja. name: el del StatfeedEvent del juego.
export const demo = {
  newMatch: (size) => play({ do: 'match', size }),
  goal: (team) => play({ do: 'goal', team }),
  stat: (name) => play({ do: 'stat', name }),
  end: () => play({ do: 'end' }),
  leave: () => play({ do: 'leave' }),
  profile: (name) => play({ do: 'profile', name }),
}
