import { useSyncExternalStore } from 'react'
import { DEMO } from './demo.js'
import { demo } from './live.js'
import { getMe, lookupProfile } from './ranks.js'

// De quién es la pestaña Perfil: el jugador que se haya puesto a mano o, si no, el que la app
// detecta en las partidas. { primaryId, name }; platform solo si se puso a mano.
const KEY = 'rl-profile-player'
const FRESH_MS = 5 * 60 * 1000 // al volver a la pestaña no se pide otra vez

let chosen = null
try { chosen = JSON.parse(localStorage.getItem(KEY)) } catch { /* corrupto: como si no hubiera */ }
let loaded = null // { id, at, data }
const subs = new Set()
const notify = () => subs.forEach((f) => f())
export const useChosenPlayer = () => useSyncExternalStore((cb) => { subs.add(cb); return () => subs.delete(cb) }, () => chosen)

// Un jugador puede venir solo con su nombre, desde el buscador.
export const playerKey = (p) => p.primaryId || `${p.platform}|${p.name.toLowerCase()}`

// --- Favoritos: [{ primaryId, name }], en el orden en que se guardaron ---
const FAVORITES_KEY = 'rl-profile-favorites'
let favorites = []
try { if (!DEMO) favorites = JSON.parse(localStorage.getItem(FAVORITES_KEY)) || [] } catch { /* corrupto: vacío */ }
export const useFavorites = () => useSyncExternalStore((cb) => { subs.add(cb); return () => subs.delete(cb) }, () => favorites)
export function toggleFavorite({ primaryId, name }) {
  const rest = favorites.filter((f) => f.primaryId !== primaryId)
  saveFavorites(rest.length < favorites.length ? rest : [...rest, { primaryId, name }])
}
function saveFavorites(list) {
  favorites = list
  try { if (!DEMO) localStorage.setItem(FAVORITES_KEY, JSON.stringify(favorites)) } catch { /* lleno */ }
  notify()
}
// De una copia de seguridad: suma los que falten. -> cuántos.
export function addFavorites(list) {
  const missing = [...new Map(list.map((f) => [f.primaryId, f])).values()].filter((f) => !favorites.some((g) => g.primaryId === f.primaryId))
  if (missing.length) saveFavorites([...favorites, ...missing])
  return missing.length
}

const DEMO_PLAYER = { primaryId: 'demo', name: 'RocketFan' }
export const currentPlayer = () => (DEMO ? DEMO_PLAYER : chosen || getMe())

export const getChosenPlayer = () => chosen
export function setChosenPlayer(player) {
  chosen = player
  try { player ? localStorage.setItem(KEY, JSON.stringify(player)) : localStorage.removeItem(KEY) } catch { /* lleno */ }
  notify()
}
export const forgetPlayer = () => setChosenPlayer(null)

// Busca ese nombre y, si existe, se queda. Rechaza con .status 404 si no hay nadie.
export async function choosePlayer(platform, name) {
  const data = await lookupProfile({ platform, name })
  loaded = { id: data.playerId, at: Date.now(), data }
  setChosenPlayer({ primaryId: data.playerId, name, platform })
}

// -> { at, data } del jugador, de hace menos de 5 min; force para pedirlo otra vez.
export async function loadProfile(player, force) {
  if (DEMO) return { at: Date.now(), data: await demo.profile(player.name) }
  if (!force && loaded?.id === playerKey(player) && Date.now() - loaded.at < FRESH_MS) return loaded
  loaded = { id: playerKey(player), at: Date.now(), data: await lookupProfile(player, force) }
  return loaded
}
