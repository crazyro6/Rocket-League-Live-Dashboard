// Rangos: los pide y los guarda Rust (src-tauri/src/ranks.rs). Aquí queda el token de Prime de
// quien tenga uno, y quién eres. Los errores llegan como { status, message }.
import { invoke } from '@tauri-apps/api/core'

const TOKEN_KEY = 'rl-prime-token'
export const getPrimeToken = () => localStorage.getItem(TOKEN_KEY) || ''
export const setPrimeToken = (token) => (token ? localStorage.setItem(TOKEN_KEY, token) : localStorage.removeItem(TOKEN_KEY))
export const testPrimeToken = (token) => invoke('rank_token_check', { token })

// El perfil completo de la pestaña Perfil. player = { primaryId, name } o { platform, name }.
export const lookupProfile = ({ primaryId, platform, name }, fresh = false) =>
  invoke('rank_profile', { token: getPrimeToken(), player: { primaryId, platform, name }, fresh })

// Quién eres según la última partida, o null.
const ME_KEY = 'rl-mmr-source'
export function rememberMe({ primaryId, name }) {
  localStorage.setItem(ME_KEY, JSON.stringify({ primaryId, name }))
}
export function getMe() {
  // Hasta la 0.3.1 solo se guardaba playerId, que en Epic es el mismo que primaryId.
  const { playerId, primaryId = playerId, name = '' } = JSON.parse(localStorage.getItem(ME_KEY) || '{}')
  return primaryId && (name || primaryId.startsWith('Epic|')) ? { primaryId, name } : null
}
