// Servidor de rangos: guarda el token de Prime y solo responde "rango de este jugador".
// Solo escucha en esta máquina; llega aquí el Worker de roypara.com por el túnel (README.md).
//
//   GET /rank?id=Epic|abc|0&name=Fulano[&fresh=1]  { segments } con la forma de tracker.gg
//   …&full=1                                       el perfil completo; también sin id: platform=Epic&name=Fulano
//   GET /health                                    estado y caducidad, sin gastar Prime
import http from 'node:http'
import process from 'node:process'
import { pathToFileURL } from 'node:url'
import { checkPrime, getFullProfile, getPrimeProfile, remember } from '../src/prime.js'

const MIN = 60 * 1000
const TTL = 15 * MIN          // también para los no encontrados
const FRESH_TTL = 30 * 1000   // tu propio MMR tras la partida
const IP_PER_MIN = 60         // una partida son ~8 consultas
const PRIME_PER_MIN = 120     // peticiones reales; cada jugador nuevo son hasta 5
const REFUSED_PAUSE = 5 * MIN // Prime rechaza el token: no insistir con cada jugador
const OUTAGE = 5              // fallos seguidos: es Prime, no un jugador
const WARN_DAYS = 7

const ID = /^[a-z0-9]{2,12}\|[\w-]{1,64}\|\d{1,2}$/i
const PLATFORMS = ['Epic', 'Steam', 'PS4', 'XboxOne'] // en Switch, Prime casi nunca da el nombre
const fail = (status, message) => Object.assign(new Error(message), { status })

export function createRanks({ token, fetch = globalThis.fetch }) {
  const cache = new Map()
  const inflight = new Map()
  const status = { ok: true, expiresAt: null, lastError: null }
  let refusedUntil = 0
  let failures = 0
  let minute = { start: 0, prime: 0, ips: new Map() }

  const thisMinute = () => {
    if (Date.now() - minute.start >= MIN) minute = { start: Date.now(), prime: 0, ips: new Map() }
    return minute
  }
  const api = { token, fetch: (...args) => { thisMinute().prime++; return fetch(...args) } }

  function failed(err) {
    // Solo el motivo: ni el token ni a quién se buscaba.
    status.ok = false
    status.lastError = err.status ? err.message : err.name
    console.error(`[PRIME] ${status.lastError}`)
    if ([401, 403, 409].includes(err.status)) refusedUntil = Date.now() + REFUSED_PAUSE
  }

  async function lookup(key, ask) {
    try {
      const data = await ask()
      remember(cache, key, { at: Date.now(), data })
      Object.assign(status, { ok: true, lastError: null })
      failures = 0
      return data
    } catch (err) {
      if (err.status === 400) throw err
      if (err.status === 404) {
        remember(cache, key, { at: Date.now(), data: null })
        throw err
      }
      failed(err)
      // 502 = solo este jugador, la app reintenta luego; 503 = no hay servicio, busca en otro sitio.
      throw fail(err.status === 502 && ++failures < OUTAGE ? 502 : 503, 'unavailable')
    }
  }

  async function rank(params, ip) {
    const id = params.get('id') ?? ''
    const name = params.get('name') ?? ''
    const epic = /^epic\|/i.test(id)
    const full = params.has('full')
    const platform = params.get('platform')
    const byName = full && !id && PLATFORMS.includes(platform)
    if (!(byName || ID.test(id)) || name.length > 64 || /\p{Cc}/u.test(name) || (!name && !epic)) throw fail(400, 'invalid player')

    const { ips } = thisMinute()
    ips.set(ip, (ips.get(ip) ?? 0) + 1)
    if (ips.get(ip) > IP_PER_MIN) throw fail(429, 'too many requests')

    // Fuera de Epic se busca por nombre: con otro nombre, la respuesta puede ser otra.
    const key = (full ? 'full|' : '') + (byName ? `${platform}|${name.toLowerCase()}` : epic ? id : `${id}|${name}`)
    const hit = cache.get(key)
    if (hit && Date.now() - hit.at < (params.has('fresh') && hit.data ? FRESH_TTL : TTL)) {
      if (!hit.data) throw fail(404, 'player not found')
      return hit.data
    }
    if (inflight.has(key)) return inflight.get(key)
    if (Date.now() < refusedUntil) throw fail(503, 'unavailable')
    if (thisMinute().prime >= PRIME_PER_MIN) throw fail(429, 'too many requests')
    const job = lookup(key, () => (full ? getFullProfile(byName ? { platform, name } : { primaryId: id, name }, api) : getPrimeProfile(id, name, api))).finally(() => inflight.delete(key))
    inflight.set(key, job)
    return job
  }

  // No arranca el cliente de Rocket League de Prime ni echa a nadie de la partida.
  async function checkToken() {
    const { expiresAt, account } = await checkPrime(api)
    status.expiresAt = expiresAt
    return { expiresAt, account }
  }

  async function answer(req) {
    try {
      if (req.method !== 'GET') throw fail(405, 'method')
      const url = new URL(req.url, 'http://localhost')
      if (url.pathname === '/health') return [status.ok ? 200 : 503, status]
      if (url.pathname !== '/rank') throw fail(404, 'not found')
      return [200, await rank(url.searchParams, clientKey(req.headers['x-client-ip']))]
    } catch (err) {
      // La app distingue este 404 del de una ruta que no existe.
      const message = err.status === 404 && err.message !== 'not found' ? 'player not found' : err.message
      return err.status ? [err.status, { error: message }] : [400, { error: 'bad request' }]
    }
  }

  const server = http.createServer(async (req, res) => {
    const [code, body] = await answer(req)
    res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', ...(code === 429 && { 'retry-after': '60' }) })
    res.end(JSON.stringify(body))
  })
  return { server, checkToken, failed }
}

// En IPv6 cada casa tiene un /64 entero: se cuenta como una sola.
export const clientKey = (ip = '') => (ip.includes(':') ? ip.split('::')[0].split(':').slice(0, 4).join(':') : ip)

async function main() {
  const token = process.env.PRIME_TOKEN?.trim() ?? ''
  // Con un carácter raro, el error de fetch llevaría el token al registro.
  if (!/^[\x21-\x7e]+$/.test(token)) {
    console.error('Falta PRIME_TOKEN, o tiene caracteres que no valen')
    process.exit(1)
  }
  const { server, checkToken, failed } = createRanks({ token })

  if (process.argv.includes('--check')) {
    const { expiresAt, account } = await checkToken()
    console.log(`Acceso hasta: ${expiresAt}\nCuenta del token: ${account ?? '(el cliente de Prime no ha arrancado: consulta un rango y repite)'}`)
    return
  }

  const daily = async () => {
    try {
      const { expiresAt } = await checkToken()
      if (!expiresAt) return console.warn('Prime no dice cuándo caduca el token')
      const days = Math.floor((new Date(expiresAt) - Date.now()) / (24 * 60 * MIN))
      if (days >= WARN_DAYS) return console.log(`Token de Prime válido hasta ${expiresAt}`)
      const text = `El token de Prime de RL Match Pulse caduca el ${expiresAt} (${days} días)`
      console.warn(text)
      if (process.env.ALERT_URL) await fetch(process.env.ALERT_URL, { method: 'POST', body: text, signal: AbortSignal.timeout(10000) })
    } catch (err) {
      failed(err)
    }
  }
  server.listen(Number(process.env.PORT) || 8787, '127.0.0.1', () => console.log('Servidor de rangos en marcha'))
  daily()
  setInterval(daily, 24 * 60 * MIN)
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
