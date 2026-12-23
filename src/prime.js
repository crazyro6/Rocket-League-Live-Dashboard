// Rangos desde Prime (https://prime.rocketplanet.gg/docs), como alternativa a
// tracker.gg. Devuelve la misma forma de perfil que tracker.gg para que el front
// no distinga la fuente.
const BASE = 'https://prime.rocketplanet.gg'
const TIMEOUT_MS = 30 * 1000 // la primera petición arranca el cliente de RL en Prime y tarda más

// Prefijo del PrimaryId del juego → plataforma de Prime
const PLATFORMS = {
  epic: 'Epic', steam: 'Steam', ps4: 'PS4', ps5: 'PS4', psn: 'PS4', playstation: 'PS4',
  xboxone: 'XboxOne', xbox: 'XboxOne', xbl: 'XboxOne', switch: 'Switch', nintendo: 'Switch',
}
const ROMAN = ['I', 'II', 'III', 'IV']
const TIERS = ['Bronze', 'Silver', 'Gold', 'Platinum', 'Diamond', 'Champion', 'Grand Champion']

const fail = (status, message) => Object.assign(new Error(message), { status })

// Olvida lo más viejo: en el servidor (server/) esto vive meses y no puede crecer sin fin.
export function remember(map, key, value, max = 5000) {
  map.delete(key)
  map.set(key, value)
  if (map.size > max) map.delete(map.keys().next().value)
}

// api = { token, fetch }: en la app, el fetch de Tauri (el del navegador no puede por CORS).
async function query(api, service, body, timeout = TIMEOUT_MS) {
  const res = await api.fetch(`${BASE}/${service}`, {
    method: 'QUERY',
    headers: { Authorization: `Bearer ${api.token}`, 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(timeout),
  })
  const json = await res.json().catch(() => null)
  const type = json?.Error?.Type
  if (type === 'InvalidPlayer') throw fail(404, 'Player not found on Prime')
  // 401/403/409 = token, caducidad o cuenta: el front lo muestra como aviso.
  if ([401, 403, 409].includes(res.status)) throw fail(res.status, type || `HTTP ${res.status}`)
  // Un error también puede venir con HTTP 200.
  if (!res.ok || type || !json?.Result) throw fail(502, `Prime ${service}: ${type || `HTTP ${res.status}`}`)
  return json.Result
}

// Los rangos viven en la cuenta de Epic. Para otras plataformas se busca por
// nombre y solo se acepta la cuenta cuyo ID enlazado coincide, para no enseñar
// el rango de otra persona que se llame igual. La búsqueda da 100 resultados como
// mucho: si no aparece, se prueba el ID de la plataforma (en PS4 suele responder).
const playerIds = new Map()
export async function toPlayerId(api, primaryId, name) {
  const [rawPlatform, id] = primaryId.split('|')
  const platform = PLATFORMS[rawPlatform.toLowerCase()]
  if (!platform || !id) throw fail(400, 'Invalid PrimaryId')
  if (platform === 'Epic') return `Epic|${id}|0`
  if (!playerIds.has(primaryId)) {
    const { Users = [] } = await query(api, 'Resolver/SearchUsers', { Platform: platform, SearchTerm: name })
    const user = Users.find((u) => u.LinkedAccounts?.some((a) => a.IdentityProvider === platform && a.AccountID === id))
    if (!user && platform === 'Switch') throw fail(404, 'Player not found on Prime') // no acepta sus ID
    if (!user) return `${platform}|${id}|0`
    remember(playerIds, primaryId, `Epic|${user.AccountID}|0`)
  }
  return playerIds.get(primaryId)
}

function tierName(tier) {
  if (tier === 0) return 'Unranked'
  if (tier === 22) return 'Supersonic Legend'
  const group = TIERS[Math.floor((tier - 1) / 3)]
  return group ? `${group} ${ROMAN[(tier - 1) % 3]}` : `Tier ${tier}`
}

// PsyNet usa la escala interna (~50); el juego y tracker.gg muestran x20 + 100.
const toMmr = (v) => Math.round(v * 20 + 100)

export function skillsProfile(skills) {
  return {
    segments: skills.map((s) => ({
      type: 'playlist',
      attributes: { playlistId: s.Playlist },
      stats: {
        tier: { value: s.Tier, metadata: { name: tierName(s.Tier) } },
        ...(s.Tier > 0 && s.Tier < 22 && { division: { value: s.Division, metadata: { name: `Division ${ROMAN[s.Division] ?? s.Division}` } } }),
        rating: { value: toMmr(s.MMR) },
      },
    })),
  }
}

// Totales de carrera (victorias, goles, % de tiros). Las rutas que los dan juntos
// (GetStatLeaderboardValuesFor*) devuelven HTTP 500, así que se piden uno a uno.
// Se guardan un rato para no repetirlos en cada sondeo de MMR. Son un extra: si
// fallan, el rango sale igual.
const CAREER_TTL = 10 * 60 * 1000
const careers = new Map()
async function getCareer(api, playerId) {
  const hit = careers.get(playerId)
  if (hit && Date.now() - hit.at < CAREER_TTL) return hit.segments
  try {
    const [wins, goals, shots] = await Promise.all(['Wins', 'Goals', 'Shots'].map(async (Stat) => {
      const r = await query(api, 'Stats/GetStatLeaderboardValueForUser', { PlayerID: playerId, Stat }, 5000)
      return r.bHasValue ? Number(r.Value) : null // Value llega como texto
    }))
    const show = (n) => ({ displayValue: n?.toLocaleString('en-US') })
    const segments = [{
      type: 'overview',
      stats: {
        wins: show(wins),
        goals: show(goals),
        goalShotRatio: { displayValue: goals != null && shots ? ((goals / shots) * 100).toFixed(1) : undefined },
      },
    }]
    remember(careers, playerId, { at: Date.now(), segments })
    return segments
  } catch (err) {
    console.warn(`[PRIME] career stats: ${err.message}`)
    return hit?.segments ?? []
  }
}

export async function getPrimeProfile(primaryId, name, { token, fetch = globalThis.fetch }) {
  const api = { token, fetch }
  const playerId = await toPlayerId(api, primaryId, name)
  const [{ Skills = [] }, career] = await Promise.all([
    query(api, 'Skills/GetPlayerSkill', { PlayerID: playerId }),
    getCareer(api, playerId),
  ])
  // Vacío con un ID de plataforma = Prime no lo conoce, no "sin rango".
  if (!Skills.length && !playerId.startsWith('Epic|')) throw fail(404, 'Player not found on Prime')
  return { segments: [...skillsProfile(Skills).segments, ...career] }
}

// De un nombre a su cuenta de Epic, que es donde están los datos. Tiene que coincidir entero.
async function findPlayer(api, platform, name) {
  if (platform === 'Epic') return `Epic|${(await query(api, 'Resolver/ResolveUser', { User: name })).AccountID}|0`
  const { Users = [] } = await query(api, 'Resolver/SearchUsers', { Platform: platform, SearchTerm: name })
  const same = (a) => a.IdentityProvider === platform && a.DisplayName?.toLowerCase() === name.toLowerCase()
  const user = Users.find((u) => u.LinkedAccounts?.some(same))
  if (!user) throw fail(404, 'Player not found on Prime')
  return `Epic|${user.AccountID}|0`
}

// Todo lo que se enseña en la pestaña Perfil, en una sola petición. who = { primaryId, name }
// o { platform, name }. El nivel y la XP no están: Prime solo los da de la cuenta del token.
export async function getFullProfile({ primaryId, platform, name }, { token, fetch = globalThis.fetch }) {
  const api = { token, fetch }
  const playerId = primaryId ? await toPlayerId(api, primaryId, name) : await findPlayer(api, platform, name)
  const { PlayerData, Leaderboards = [], Skills = [], RewardLevels, ClubDetails } = await query(api, 'Players/GetFullProfile', { PlayerID: playerId })
  return {
    playerId,
    name: PlayerData?.PlayerName || name,
    club: ClubDetails?.ClubName ? { name: ClubDetails.ClubName, tag: ClubDetails.ClubTag } : null, // sin sus miembros
    stats: Object.fromEntries(Leaderboards.filter((l) => l.bHasValue).map((l) => [l.LeaderboardID, Number(l.Value)])),
    reward: { level: RewardLevels?.SeasonLevel ?? 0, wins: RewardLevels?.SeasonLevelWins ?? 0 },
    modes: Skills.map((s) => ({
      playlist: s.Playlist,
      tier: s.Tier,
      rank: tierName(s.Tier),
      division: s.Tier > 0 && s.Tier < 22 ? ROMAN[s.Division] : null,
      mmr: toMmr(s.MMR),
      matches: s.MatchesPlayed,
      streak: s.WinStreak, // negativa: derrotas seguidas
    })),
  }
}

// Comprueba un token sin arrancar el cliente de Rocket League de Prime (arrancarlo echa
// del juego a la cuenta del token). account = la cuenta de ese cliente, si ya estaba en marcha.
export async function checkPrime(api) {
  const { ExpiresAt } = await query(api, 'Authorizations/GetAuthorizationInfo', {}, 10000)
  const { Client } = await query(api, 'Client/GetClient', {}, 10000)
  return { expiresAt: ExpiresAt, account: Client?.PlayerID ?? null }
}
