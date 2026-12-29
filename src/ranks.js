// Rangos: los pide y los guarda Rust (src-tauri/src/ranks.rs). Aquí queda el token de Prime de
// quien tenga uno, y quién eres. Los errores llegan como { status, message, retryAfter? }.
import { invoke } from '@tauri-apps/api/core'

const TOKEN_KEY = 'rl-prime-token'
export const getPrimeToken = () => localStorage.getItem(TOKEN_KEY) || ''
export const setPrimeToken = (token) => (token ? localStorage.setItem(TOKEN_KEY, token) : localStorage.removeItem(TOKEN_KEY))
export const testPrimeToken = (token) => invoke('rank_token_check', { token })

// player = { platform, identifier, primaryId, name } -> { data, cache }
export const lookupRanks = ({ fresh = false, ...player }) => invoke('rank_lookup', { token: getPrimeToken(), player, fresh })

// El perfil completo de la pestaña Perfil. player = { primaryId, name } o { platform, name }.
export const lookupProfile = ({ primaryId, platform, name }, fresh = false) =>
  invoke('rank_profile', { token: getPrimeToken(), player: { primaryId, platform, name }, fresh })

// De dónde leer tu MMR sin la ventana abierta (lo hace Rust tras cada partida).
const ME_KEY = 'rl-mmr-source'
export async function rememberMe({ primaryId, name }) {
  const token = getPrimeToken()
  let playerId = primaryId.startsWith('Epic|') ? primaryId : null
  if (!playerId && token) playerId = await invoke('rank_player_id', { token, primaryId, name }).catch(() => null)
  localStorage.setItem(ME_KEY, JSON.stringify({ playerId, primaryId, name }))
}
// Quién eres según la última partida, o null.
export function getMe() {
  const { playerId, primaryId = playerId, name = '' } = JSON.parse(localStorage.getItem(ME_KEY) || '{}')
  return primaryId && (name || primaryId.startsWith('Epic|')) ? { primaryId, name } : null
}
export function getMmrSource() {
  // Hasta la 0.3.1 no se guardaba primaryId; en Epic es el mismo que playerId.
  const { playerId, primaryId = playerId, name = '' } = JSON.parse(localStorage.getItem(ME_KEY) || '{}')
  const token = getPrimeToken()
  if (token) return playerId ? { kind: 'prime', token, playerId } : null
  return primaryId ? { kind: 'server', primaryId, name } : null
}
