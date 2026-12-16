/* global process */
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

async function query(service, body) {
  const res = await fetch(`${BASE}/${service}`, {
    method: 'QUERY',
    headers: { Authorization: `Bearer ${process.env.PRIME_API_TOKEN}`, 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(TIMEOUT_MS),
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
async function toPlayerId(primaryId, name) {
  const [rawPlatform, id] = primaryId.split('|')
  const platform = PLATFORMS[rawPlatform.toLowerCase()]
  if (!platform || !id) throw fail(400, 'Invalid PrimaryId')
  if (platform === 'Epic') return `Epic|${id}|0`
  if (!playerIds.has(primaryId)) {
    const { Users = [] } = await query('Resolver/SearchUsers', { Platform: platform, SearchTerm: name })
    const user = Users.find((u) => u.LinkedAccounts?.some((a) => a.IdentityProvider === platform && a.AccountID === id))
    if (!user) return `${platform}|${id}|0`
    playerIds.set(primaryId, `Epic|${user.AccountID}|0`)
  }
  return playerIds.get(primaryId)
}

function tierName(tier) {
  if (tier === 0) return 'Unranked'
  if (tier === 22) return 'Supersonic Legend'
  const group = TIERS[Math.floor((tier - 1) / 3)]
  return group ? `${group} ${ROMAN[(tier - 1) % 3]}` : `Tier ${tier}`
}

export function toProfile(skills) {
  return {
    segments: skills.map((s) => ({
      type: 'playlist',
      attributes: { playlistId: s.Playlist },
      stats: {
        tier: { value: s.Tier, metadata: { name: tierName(s.Tier) } },
        ...(s.Tier > 0 && s.Tier < 22 && { division: { value: s.Division, metadata: { name: `Division ${ROMAN[s.Division] ?? s.Division}` } } }),
        // PsyNet usa la escala interna (~50); el juego y tracker.gg muestran x20 + 100.
        rating: { value: Math.round(s.MMR * 20 + 100) },
      },
    })),
  }
}

export async function getPrimeProfile(primaryId, name) {
  const playerId = await toPlayerId(primaryId, name)
  const { Skills = [] } = await query('Skills/GetPlayerSkill', { PlayerID: playerId })
  // Vacío con un ID de plataforma = Prime no lo conoce, no "sin rango".
  if (!Skills.length && !playerId.startsWith('Epic|')) throw fail(404, 'Player not found on Prime')
  return toProfile(Skills)
}
