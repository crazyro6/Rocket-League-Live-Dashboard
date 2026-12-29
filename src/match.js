// Lo que comparten las vistas para leer a un jugador.

export const PLAYLISTS = [
  { id: 10, label: '1v1', color: '#0fa292' },
  { id: 11, label: '2v2', color: '#9085e9' },
  { id: 13, label: '3v3', color: '#c98500' },
]

// El cambio de MMR se espera un rato; después (casual, o no se llegó a ver) sale «—». Igual que en
// core/src/session.rs.
const MMR_PENDING_MS = 10 * 60 * 1000
export const isMmrPending = (m, now) => m.mmrDelta == null && m.playlistId != null && m.result != null && now - m.endedAt < MMR_PENDING_MS
// El MMR que se ve de ese modo es de antes de tu última partida. history: la más reciente primero.
export const isMmrOld = (history, playlistId, now) => {
  const last = history.find((m) => m.playlistId === playlistId)
  return !!last && isMmrPending(last, now)
}

// Los bots no tienen cuenta ("Unknown|0|0").
export const isBotId = (pid) => !pid || /^unknown\|/i.test(pid) || pid.split('|')[1] === '0'

export function rankOf(profile, playlistId) {
  const stats = profile?.segments?.find((s) => s.type === 'playlist' && s.attributes?.playlistId === playlistId)?.stats
  return {
    tier: stats?.tier?.metadata?.name,
    tierValue: stats?.tier?.value,
    iconUrl: stats?.tier?.metadata?.iconUrl,
    division: stats?.division?.metadata?.name,
    mmr: stats?.rating?.value,
    career: profile?.segments?.find((s) => s.type === 'overview')?.stats,
  }
}

// 0 sin rango, 1-18 Bronce I a Campeón III, 19-21 Gran Campeón y 22 SSL: public/ranks/.
export const hasRankIcon = (tierValue) => Number.isInteger(tierValue) && tierValue >= 0 && tierValue <= 22

export const fmtClock = (s) => {
  const t = Math.max(0, Math.floor(typeof s === 'number' ? s : 0))
  return `${Math.floor(t / 60)}:${String(t % 60).padStart(2, '0')}`
}

export const signed = (n) => `${n > 0 ? '+' : ''}${n}`

// history: la más reciente primero. -> { type: 'W' | 'L' | null, count }
export function streakOf(history) {
  const type = ['W', 'L'].includes(history[0]?.result) ? history[0].result : null
  const end = history.findIndex((m) => m.result !== type)
  return { type, count: type ? (end === -1 ? history.length : end) : 0 }
}
