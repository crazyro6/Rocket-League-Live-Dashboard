import { useSyncExternalStore } from 'react'
import { DEMO } from './demo.js'
import { getSettings } from './settings.js'
import { STATS, isSaved, saveSession } from './sessions.js'

// La sesión en curso: partidas, MMR y totales. Vive fuera de React porque, al abrir la
// ventana tras horas en la bandeja, pueden entrar varias sesiones de golpe y cada una
// tiene que quedar guardada. Sobrevive a cierres (localStorage) y se copia al historial.
const KEY = 'rl-session-v1'
const EMPTY_STATS = Object.fromEntries(STATS.map((k) => [k, 0]))

export const PLAYLISTS = [
  { id: 10, label: '1v1', color: '#0fa292' },
  { id: 11, label: '2v2', color: '#9085e9' },
  { id: 13, label: '3v3', color: '#c98500' },
]

// A match's MMR change is "pending" for a while after it ends; after that we
// give up (casual game, or the rank source never showed a change) and show "—".
const MMR_PENDING_MS = 10 * 60 * 1000
export const isMmrPending = (m, now = Date.now()) => m.mmrDelta == null && m.playlistId != null && now - (m.endedAt || 0) < MMR_PENDING_MS

// history: newest first. mmrSession: { [playlistId]: { start, current } }.
// mmrSeen: last reading of every mode, played or not.
const fresh = (at) => ({ startedAt: at, history: [], mmrSession: {}, mmrActivePlaylist: null, sessionStats: { ...EMPTY_STATS }, mmrSeries: {}, mmrSeen: {} })

const isStale = (s, at) => {
  const hours = getSettings().idleHours
  const last = s.history[0]?.endedAt
  return hours > 0 && last != null && at - last > hours * 60 * 60 * 1000
}

function load() {
  try {
    const saved = DEMO ? null : JSON.parse(localStorage.getItem(KEY))
    if (saved?.startedAt && Array.isArray(saved.history) && !isStale(saved, Date.now())) return { ...fresh(0), ...saved }
  } catch { /* sin guardar o corrupta */ }
  return fresh(Date.now())
}

let session = load()
const subs = new Set()
export const getSession = () => session
export const onSessionChange = (cb) => subs.add(cb)
export const useSession = () => useSyncExternalStore((cb) => { subs.add(cb); return () => subs.delete(cb) }, getSession)

function commit(next) {
  session = next
  if (!DEMO) try { localStorage.setItem(KEY, JSON.stringify(session)) } catch { /* lleno */ }
  if (session.history.length) saveSession(toRecord(session))
  subs.forEach((f) => f())
}

const toRecord = (s) => ({
  id: s.startedAt,
  startedAt: s.startedAt,
  endedAt: s.history[0].endedAt,
  mmr: s.mmrSession,
  matches: s.history.toReversed(),
})

// La anterior ya está en el historial.
export const resetSession = (at = Date.now()) => commit(fresh(at))

// Llamar al ver actividad del juego: tras un rato sin jugar, empieza una sesión nueva.
export function touchSession(at) {
  if (isStale(session, at)) resetSession(at)
}

export function addMatch({ stats, ...match }) {
  if (isSaved(match.id)) return
  const totals = { ...session.sessionStats }
  for (const k of Object.keys(totals)) totals[k] += stats[k] || 0
  commit({
    ...session,
    // Una sesión empieza con su primera partida, no al abrir la app.
    startedAt: session.history.length ? session.startedAt : match.startedAt,
    history: [{ ...match, stats, mmrDelta: null }, ...session.history],
    sessionStats: totals,
  })
}

// A single ranked match never swings MMR more than this. A larger jump means
// a bad baseline (stale tracker.gg cache or several matches' updates merged) —
// resync the running MMR but DON'T pin a bogus +/-100 onto a match row.
const MAX_MATCH_MMR_DELTA = 50

// Lectura del MMR de un modo a la hora `at`. Si cambia, se le apunta a su partida.
export function readMmr(playlistId, mmr, at, active) {
  if (typeof mmr !== 'number' || mmr <= 0) return
  const seen = session.mmrSeen[playlistId]
  let track = session.mmrSession[playlistId]
  if (track ? track.current === mmr : !active && seen === mmr) return
  const mmrSeen = { ...session.mmrSeen, [playlistId]: mmr }
  // History is newest-first and MMR lands ~1 min after a match, so the newest
  // still-pending match of that playlist is the right one; older unresolved
  // ones (casual games, which never change MMR) have expired (see isMmrPending).
  const pending = session.history.findIndex((m) => m.playlistId === playlistId && isMmrPending(m, at) && (m.result === 'W' || m.result === 'L'))
  if (!track) {
    // Un modo que no se ha jugado en esta sesión: solo se recuerda.
    if (!active && pending === -1) return commit({ ...session, mmrSeen })
    // Primera partida del modo, y ya ha terminado: se parte de la lectura anterior.
    if (pending !== -1 && seen != null) track = { start: seen, current: seen }
  }
  const delta = track ? mmr - track.current : 0
  const series = session.mmrSeries[playlistId] || []
  let { history } = session
  if (delta && Math.abs(delta) <= MAX_MATCH_MMR_DELTA) {
    // Ranked MMR only goes up on a win, so it settles the result (e.g. a rival
    // quit while ahead: the scoreboard says loss, the game counted a win).
    if (pending !== -1) history = history.with(pending, { ...history[pending], mmrDelta: delta, mmr, result: delta > 0 ? 'W' : 'L' })
  }
  commit({
    ...session,
    history,
    mmrSeen,
    mmrSession: { ...session.mmrSession, [playlistId]: { start: track?.start ?? mmr, current: mmr } },
    mmrActivePlaylist: active ? playlistId : session.mmrActivePlaylist,
    mmrSeries: { ...session.mmrSeries, [playlistId]: [...(series.length || !track ? series : [track.start]), mmr].slice(-60) },
  })
}
