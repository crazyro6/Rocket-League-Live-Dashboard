import { useSyncExternalStore } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { DEMO, demoSessions } from './demo.js'

// Historial de sesiones terminadas y en curso, de la más antigua a la más nueva.
// Lo guarda Rust en sessions.json, en la carpeta de datos de la app.
// { id, startedAt, endedAt, mmr: { [modo]: { start, current } }, matches: [antigua → nueva] }
let state = { sessions: [], ready: false, error: '' }
const subs = new Set()
const set = (next) => { state = { ...state, ...next }; subs.forEach((f) => f()) }

const loaded = (async () => {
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

async function update(change) {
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
export const useSessions = () => useSyncExternalStore((cb) => { subs.add(cb); return () => subs.delete(cb) }, () => state)
