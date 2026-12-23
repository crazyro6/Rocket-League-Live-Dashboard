// Rangos para las tarjetas. Hace lo que antes hacía proxy.js en /tracker:
// con token de Prime los saca de Prime; sin él, del servidor de rangos (server/), que
// tiene el suyo; y si ese no responde, de tracker.gg (vía curl en Rust).
import { invoke } from '@tauri-apps/api/core'
import { fetch as tauriFetch } from '@tauri-apps/plugin-http'
import { checkPrime, getFullProfile, getPrimeProfile, toPlayerId } from './prime.js'

const TOKEN_KEY = 'rl-prime-token'
export const getPrimeToken = () => localStorage.getItem(TOKEN_KEY) || ''
export const setPrimeToken = (token) => (token ? localStorage.setItem(TOKEN_KEY, token) : localStorage.removeItem(TOKEN_KEY))

export const testPrimeToken = (token) => checkPrime({ token, fetch: tauriFetch })

const SERVER_URL = 'https://roypara.com/api/rank' // el mismo que en lib.rs y capabilities
const serverUrl = (primaryId, name) => `${SERVER_URL}?${new URLSearchParams({ id: primaryId, name: name || '' })}`
let serverDownUntil = 0

async function askServer(url) {
  const res = await tauriFetch(url, { signal: AbortSignal.timeout(35000) })
  const body = await res.json()
  if (res.ok) return body
  if (res.status === 400) throw fail(404, 'player not found')
  throw fail(res.status, body.error)
}

// -> perfil, o null si el servidor no puede contestar ahora (se prueba otra cosa).
async function getFromServer(primaryId, name, fresh) {
  if (Date.now() < serverDownUntil) return null
  try {
    return await askServer(serverUrl(primaryId, name) + (fresh ? '&fresh=1' : ''))
  } catch (err) {
    // El Worker también da 404 si la ruta no existe: solo este es "no hay tal jugador".
    if (err.status === 404 && err.message === 'player not found') throw err
    if (err.status === 502) throw err // fallo suelto de Prime: se reintenta este jugador, no el resto
    console.warn(`[RANKS] server: ${err.message || err}`)
    serverDownUntil = Date.now() + 60 * 1000
    return null
  }
}

const TRACKER_BASE = 'https://api.tracker.gg/api/v2/rocket-league/standard/profile'

// Prefijo de plataforma nuestro → segmento de tracker.gg
const TRACKER_PLATFORM_MAP = {
  epic: 'epic', steam: 'steam', psn: 'psn', playstation: 'psn', ps4: 'psn', ps5: 'psn',
  xbox: 'xbl', xboxone: 'xbl', xbl: 'xbl', switch: 'switch', nintendo: 'switch',
}

const fail = (status, message, extra) => Object.assign(new Error(message), { status }, extra)

async function fetchTrackerProfile(platform, identifier) {
  const out = await invoke('tracker_fetch', { url: `${TRACKER_BASE}/${platform}/${encodeURIComponent(identifier)}` })
  const m = out.match(/\n__HTTP_STATUS__:(\d+)\s*$/)
  const status = m ? parseInt(m[1], 10) : 0
  const body = m ? out.slice(0, m.index) : out
  if (status < 200 || status >= 300) throw fail(status, status === 404 ? 'Player not found on tracker.gg' : `Upstream HTTP ${status}`)
  let json
  try {
    json = JSON.parse(body)
  } catch {
    throw fail(502, `Non-JSON response from tracker.gg: ${body.slice(0, 100)}`)
  }
  if (json?.errors?.length) throw fail(502, json.errors[0]?.message || 'tracker.gg error')
  return json?.data ?? json
}

// --- acceso a tracker.gg ---
// tracker.gg responde 429 "Warden::Challenge" (captcha) a las ráfagas, así que cada
// consulta pasa por: caché -> cola de una en una con separación -> espera global
// creciente tras un 429/403. Mientras espera, se sirve la caché vieja.
const CACHE_KEY = 'rl-tracker-cache'
const CACHE_TTL = 15 * 60 * 1000   // consultas normales
const FRESH_TTL = 45 * 1000        // fresh (sondeo del MMR tras la partida)
const NOTFOUND_TTL = 10 * 60 * 1000
const SPACING_MS = 1500            // separación entre llamadas reales
const COOLDOWN_BASE = 60 * 1000
const COOLDOWN_MAX = 5 * 60 * 1000

const cache = new Map()
try {
  for (const [k, v] of Object.entries(JSON.parse(localStorage.getItem(CACHE_KEY) || '{}'))) cache.set(k, v)
} catch { /* caché corrupta: se empieza de cero */ }
const saveCache = () => {
  try { localStorage.setItem(CACHE_KEY, JSON.stringify(Object.fromEntries(cache))) } catch { /* lleno */ }
}

let cooldownUntil = 0
let cooldownStep = 0
let queue = Promise.resolve()
const inflight = new Map()
const sleep = (ms) => new Promise((r) => setTimeout(r, ms))
const limitedError = () => fail(429, 'tracker.gg is rate-limiting this PC', { retryAfter: Math.max(1, Math.ceil((cooldownUntil - Date.now()) / 1000)) })

// -> { data, cache: 'hit' | 'stale' | 'miss' }. Rechaza con .status (+ .retryAfter).
function getTracker(platform, identifier, fresh) {
  const key = `${platform}/${identifier.toLowerCase()}`
  const hit = cache.get(key)
  const age = hit ? Date.now() - hit.at : Infinity
  const ttl = hit?.data === null ? NOTFOUND_TTL : fresh ? FRESH_TTL : CACHE_TTL
  if (hit && age < ttl) {
    if (hit.data === null) return Promise.reject(fail(404, 'Player not found on tracker.gg'))
    return Promise.resolve({ data: hit.data, cache: 'hit' })
  }
  const stale = () => (hit && hit.data !== null ? { data: hit.data, cache: 'stale' } : null)
  if (Date.now() < cooldownUntil) return stale() ? Promise.resolve(stale()) : Promise.reject(limitedError())
  if (inflight.has(key)) return inflight.get(key)

  const job = queue.then(async () => {
    if (Date.now() < cooldownUntil) {
      const s = stale()
      if (s) return s
      throw limitedError()
    }
    try {
      const data = await fetchTrackerProfile(platform, identifier)
      cooldownStep = 0
      cache.set(key, { at: Date.now(), data })
      saveCache()
      return { data, cache: 'miss' }
    } catch (err) {
      if (err.status === 404) {
        cache.set(key, { at: Date.now(), data: null })
        saveCache()
      } else if (err.status === 429 || err.status === 403) {
        cooldownStep++
        cooldownUntil = Date.now() + Math.min(COOLDOWN_BASE * 2 ** (cooldownStep - 1), COOLDOWN_MAX)
        console.warn(`[TRACKER] rate-limited (${err.status}) — cooling down ${Math.round((cooldownUntil - Date.now()) / 1000)}s`)
        const s = stale()
        if (s) return s
        throw limitedError()
      }
      throw err
    } finally {
      await sleep(SPACING_MS)
    }
  })
  queue = job.catch(() => {})
  inflight.set(key, job)
  job.then(() => inflight.delete(key), () => inflight.delete(key))
  return job
}

// El perfil completo de la pestaña Perfil. who = { primaryId, name } o { platform, name }.
export function lookupProfile({ primaryId, platform, name }, fresh) {
  const token = getPrimeToken()
  if (token) return getFullProfile({ primaryId, platform, name }, { token, fetch: tauriFetch })
  return askServer(`${SERVER_URL}?${new URLSearchParams({ full: 1, name, ...(primaryId ? { id: primaryId } : { platform }), ...(fresh && { fresh: 1 }) })}`)
}

// De dónde leer tu MMR sin la ventana abierta (lo hace Rust tras cada partida).
const ME_KEY = 'rl-mmr-source'
export async function rememberMe({ primaryId, name }) {
  const token = getPrimeToken()
  let playerId = primaryId.startsWith('Epic|') ? primaryId : null
  if (!playerId && token) playerId = await toPlayerId({ token, fetch: tauriFetch }, primaryId, name).catch(() => null)
  localStorage.setItem(ME_KEY, JSON.stringify({ playerId, primaryId, name }))
}
// Quién eres según la última partida, o null.
export function getMe() {
  const { playerId, primaryId = playerId, name = '' } = JSON.parse(localStorage.getItem(ME_KEY) || '{}')
  return primaryId && (name || primaryId.startsWith('Epic|')) ? { primaryId, name } : null
}
export function getMmrSource() {
  // Hasta la 0.3.1 no se guardaba primaryId; en Epic es el mismo que playerId.
  const { playerId, primaryId = playerId, name } = JSON.parse(localStorage.getItem(ME_KEY) || '{}')
  const token = getPrimeToken()
  if (token) return playerId ? { kind: 'prime', token, playerId } : null
  return primaryId ? { kind: 'server', url: `${serverUrl(primaryId, name)}&fresh=1` } : null
}

// -> { data, cache }. Rechaza con .status (+ .retryAfter), como hacía /tracker.
export async function lookupRanks({ platform, identifier, primaryId, name, fresh }) {
  const token = getPrimeToken()
  if (token && primaryId) {
    return { data: await getPrimeProfile(primaryId, name || identifier, { token, fetch: tauriFetch }), cache: 'prime' }
  }
  const data = primaryId && await getFromServer(primaryId, name || identifier, fresh)
  if (data) return { data, cache: 'server' }
  const trackerPlatform = TRACKER_PLATFORM_MAP[(platform || '').toLowerCase()]
  if (!trackerPlatform || !identifier) throw fail(400, `Invalid platform or identifier (got ${platform}/${identifier})`)
  return getTracker(trackerPlatform, identifier, fresh)
}
