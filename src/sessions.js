import { useSyncExternalStore } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { DEMO, demoSessions } from './demo.js'

// Historial de sesiones terminadas y en curso, de la más antigua a la más nueva.
// Lo guarda Rust en sessions.json, en la carpeta de datos de la app.
// { id, startedAt, endedAt, mmr: { [modo]: { start, current } }, matches: [antigua → nueva] }
export const STATS = ['goals', 'assists', 'saves', 'shots', 'score', 'demos', 'mvps']
let state = { sessions: [], ready: false, error: '' }
const subs = new Set()
const set = (next) => { state = { ...state, ...next }; subs.forEach((f) => f()) }

export const loaded = (async () => {
  if (DEMO) return set({ sessions: demoSessions(), ready: true })
  if (typeof window === 'undefined') return // tests
  try {
    const text = await invoke('sessions_load')
    set({ sessions: text ? JSON.parse(text).sessions : [], ready: true })
  } catch (err) {
    // No se guarda nada encima de un archivo que no se ha podido leer.
    set({ error: String(err?.message || err) })
  }
})()

let lastUpdate = Promise.resolve()
// true = todo lo apuntado hasta ahora está en el disco.
export const saved = () => lastUpdate.then(() => state.ready && !state.error)
// Las partidas de la bandeja pueden llegar dos veces, si la app se cerró sin confirmarlas.
export const isSaved = (matchId) => state.sessions.some((s) => s.matches.some((m) => m.id === matchId))

const update = (change) => (lastUpdate = write(change))
async function write(change) {
  await loaded
  if (!state.ready) return
  set({ sessions: change(state.sessions) })
  if (DEMO) return
  try {
    await invoke('sessions_save', { text: JSON.stringify({ version: 1, sessions: state.sessions }) })
    if (state.error) set({ error: '' })
  } catch (err) {
    set({ error: String(err) })
  }
}

export const saveSession = (session) => update((list) =>
  [...list.filter((s) => s.id !== session.id), session].sort((a, b) => a.startedAt - b.startedAt))
export const deleteSession = (id) => update((list) => list.filter((s) => s.id !== id))

// --- Copia de seguridad ---
export const exportSessions = () => JSON.stringify({ app: 'rl-match-pulse', version: 1, exportedAt: Date.now(), sessions: state.sessions }, null, 2)

const num = (v) => {
  if (!Number.isFinite(v)) throw new Error('invalid number')
  return v
}
const optional = (v) => (v == null ? null : num(v))

// El archivo viene de fuera: se rehace campo a campo, y si algo no cuadra no entra nada.
export function parseBackup(text) {
  const { version, sessions } = JSON.parse(text)
  if (version !== 1 || !Array.isArray(sessions)) throw new Error('unknown format')
  return sessions.map((s) => {
    if (!s.matches.length) throw new Error('empty session')
    return {
      id: num(s.id),
      startedAt: num(s.startedAt),
      endedAt: num(s.endedAt),
      mmr: Object.fromEntries(Object.entries(s.mmr).map(([mode, m]) => [num(Number(mode)), { start: num(m.start), current: num(m.current) }])),
      matches: s.matches.map((m) => ({
        id: String(m.id),
        startedAt: num(m.startedAt),
        endedAt: num(m.endedAt),
        blueScore: num(m.blueScore),
        orangeScore: num(m.orangeScore),
        result: ['W', 'L'].includes(m.result) ? m.result : null,
        playlistId: optional(m.playlistId),
        stats: Object.fromEntries(STATS.map((k) => [k, num(m.stats[k] ?? 0)])),
        mmrDelta: optional(m.mmrDelta),
        ...(m.mmr != null && { mmr: num(m.mmr) }),
      })),
    }
  })
}

// Suma lo que falte; de una sesión que ya está, se queda la que tenga más partidas.
// -> cuántas sesiones han entrado.
export async function importSessions(text) {
  const incoming = parseBackup(text)
  let added = 0
  await update((list) => {
    const byId = new Map(list.map((s) => [s.id, s]))
    for (const s of incoming) {
      if (s.matches.length <= (byId.get(s.id)?.matches.length ?? 0)) continue
      byId.set(s.id, s)
      added++
    }
    return [...byId.values()].sort((a, b) => a.startedAt - b.startedAt)
  })
  if (state.error) throw new Error(state.error)
  return added
}

export const useSessions = () => useSyncExternalStore((cb) => { subs.add(cb); return () => subs.delete(cb) }, () => state)
