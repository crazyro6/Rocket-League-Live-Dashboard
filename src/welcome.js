import { useSyncExternalStore } from 'react'
import { DEMO } from './demo.js'

// La guía de la primera vez (components/Welcome.jsx). Se guarda por qué paso va, porque para
// conectar el juego es normal cerrar la ventana a la mitad; 'done' = terminada o saltada.
export const STEPS = ['lang', 'game', 'player', 'tour']
const KEY = 'rl-welcome'
// Quien actualiza y ya usaba la app no la ve: tiene partidas, un perfil o ajustes cambiados.
const USED = ['rl-last-me', 'rl-me-primary-id', 'rl-mmr-source', 'rl-profile-player', 'rl-profile-favorites', 'rl-settings', 'rl-prime-token']

const save = (value) => {
  try { if (!DEMO) localStorage.setItem(KEY, value) } catch { /* lleno */ }
}

function load() {
  if (DEMO) return null
  try {
    const saved = localStorage.getItem(KEY)
    if (STEPS.includes(saved)) return saved
    const first = saved === null && !USED.some((k) => localStorage.getItem(k) !== null)
    save(first ? STEPS[0] : 'done')
    return first ? STEPS[0] : null
  } catch { return null } // sin almacenamiento saldría cada vez
}

let step = load() // null = no se enseña
const subs = new Set()
export const getWelcomeStep = () => step
export const useWelcomeStep = () => useSyncExternalStore((cb) => { subs.add(cb); return () => subs.delete(cb) }, getWelcomeStep)
export function goToStep(next) {
  step = next
  save(next ?? 'done')
  subs.forEach((f) => f())
}
export const openWelcome = () => goToStep(STEPS[0])
export const closeWelcome = () => goToStep(null)
