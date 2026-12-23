// Cálculos del historial de sesiones, sin nada de React.
const DAY = 24 * 60 * 60 * 1000

// Lo jugado de verdad en una partida. Con tope: si el PC se suspendió a medias, no son 9 horas.
export const matchTime = (m) => Math.min(Math.max(0, (m.endedAt || 0) - (m.startedAt || m.endedAt || 0)), 30 * 60 * 1000)

// Sesiones con al menos una partida dentro del filtro, y solo con esas partidas.
export const filterSessions = (sessions, { since = 0, until = Infinity, playlistId = null }) =>
  sessions
    .map((s) => ({ ...s, matches: s.matches.filter((m) => m.endedAt >= since && m.endedAt < until && (playlistId == null || m.playlistId === playlistId)) }))
    .filter((s) => s.matches.length)

export function summarize(sessions) {
  const matches = sessions.flatMap((s) => s.matches)
  const wins = matches.filter((m) => m.result === 'W').length
  const losses = matches.filter((m) => m.result === 'L').length
  const deltas = matches.filter((m) => m.mmrDelta != null)
  const sum = (key) => matches.reduce((n, m) => n + (m.stats?.[key] || 0), 0)
  return {
    sessions: sessions.length,
    games: matches.length,
    wins,
    losses,
    winRate: wins + losses ? Math.round((wins / (wins + losses)) * 100) : null,
    time: matches.reduce((n, m) => n + matchTime(m), 0),
    mmr: deltas.length ? deltas.reduce((n, m) => n + m.mmrDelta, 0) : null, // null = no se sabe
    goals: sum('goals'), assists: sum('assists'), saves: sum('saves'), shots: sum('shots'), demos: sum('demos'), mvps: sum('mvps'),
  }
}

// MMR tras cada partida que lo cambió, en orden. `i` es la posición entre todas ellas.
export const mmrPoints = (sessions) =>
  sessions.flatMap((s) => s.matches.filter((m) => m.mmr != null).map((m) => ({ at: m.endedAt, playlistId: m.playlistId, mmr: m.mmr, delta: m.mmrDelta })))
    .map((p, i) => ({ ...p, i }))

const startOf = {
  day: (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate()),
  week: (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate() - ((d.getDay() + 6) % 7)), // lunes
  month: (d) => new Date(d.getFullYear(), d.getMonth(), 1),
}
const nextOf = {
  day: (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1),
  week: (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + 7),
  month: (d) => new Date(d.getFullYear(), d.getMonth() + 1, 1),
}

// Tiempo jugado por día, semana o mes, según lo que quepa. También los que están a cero.
export function playtime(sessions, since, until) {
  const span = until - since
  const unit = span <= 31 * DAY ? 'day' : span <= 200 * DAY ? 'week' : 'month'
  const buckets = []
  for (let d = startOf[unit](new Date(since)); d.getTime() <= until; d = nextOf[unit](d)) buckets.push({ start: d.getTime(), time: 0, games: 0 })
  for (const m of sessions.flatMap((s) => s.matches)) {
    const b = buckets.findLast((x) => x.start <= m.endedAt)
    if (!b) continue
    b.time += matchTime(m)
    b.games++
  }
  return { unit, buckets }
}

// Marcas redondas de un eje que cubran de min a max.
export function ticks(min, max, count = 4, steps = [1, 2, 5]) {
  const raw = (max - min || 1) / count
  const mag = 10 ** Math.floor(Math.log10(raw))
  const step = Math.max(1, [...steps, 10].map((s) => s * mag).find((s) => s >= raw))
  const out = []
  for (let v = Math.floor(min / step) * step; ; v += step) {
    out.push(v)
    if (v >= max) return out
  }
}
