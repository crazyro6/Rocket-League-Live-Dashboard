import { useSyncExternalStore } from 'react'
import { getVersion } from '@tauri-apps/api/app'
import { Channel, invoke } from '@tauri-apps/api/core'

// Avisa de que hay una versión nueva en GitHub, y la instala si se pulsa Actualizar.
export const REPO_URL = 'https://github.com/crazyro6/Rocket-League-Live-Dashboard'
export const KOFI_URL = 'https://ko-fi.com/roypara'
export const DOWNLOAD_URL = `${REPO_URL}/releases/latest/download/RL-Match-Pulse-setup.exe`
export const NEWS_URL = `${REPO_URL}/releases/latest`
const API_URL = 'https://api.github.com/repos/crazyro6/Rocket-League-Live-Dashboard/releases/latest'
const KEY = 'rl-update' // { at, version, dismissed }: última consulta y versión a la que se dijo «ahora no»
const EVERY_MS = 12 * 60 * 60 * 1000 // la ventana se abre muchas veces al día

export function isNewer(version, current) {
  const [a, b] = [version, current].map((v) => v.split('.').map(Number))
  const i = a.findIndex((n, k) => n !== b[k])
  return i !== -1 && a[i] > b[i]
}

let found = '' // versión nueva que hay que anunciar
export const available = () => found
const subs = new Set()
const announce = (version) => { found = version; subs.forEach((f) => f()) }
export const useUpdate = () => useSyncExternalStore((cb) => { subs.add(cb); return () => subs.delete(cb) }, available)

const read = () => {
  try { return JSON.parse(localStorage.getItem(KEY)) || {} } catch { return {} }
}
const save = (next) => {
  try { localStorage.setItem(KEY, JSON.stringify({ ...read(), ...next })) } catch { /* lleno */ }
}

// -> la versión nueva, o '' si ya es la última. Rechaza si no se puede saber.
export async function checkForUpdate() {
  const res = await fetch(API_URL, { signal: AbortSignal.timeout(10000) })
  if (!res.ok) throw new Error(`HTTP ${res.status}`)
  const version = String((await res.json()).tag_name).replace(/^v/, '')
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`unexpected version ${version}`)
  save({ at: Date.now(), version })
  announce(isNewer(version, await getVersion()) ? version : '')
  return found
}

// Al abrir la ventana. Sin internet no se dice nada: ya se verá la próxima vez.
export async function checkOnOpen() {
  try {
    const { at = 0, version, dismissed } = read()
    const latest = Date.now() - at < EVERY_MS ? version : await checkForUpdate()
    announce(latest && latest !== dismissed && isNewer(latest, await getVersion()) ? latest : '')
  } catch (err) {
    console.warn('[UPDATE]', err.message)
  }
}

// La descarga e instala Rust (update_install), que cierra la app y la vuelve a abrir: si va bien,
// esto no acaba. `onProgress` recibe el porcentaje descargado.
export function installUpdate(onProgress) {
  const channel = new Channel()
  channel.onmessage = onProgress
  return invoke('update_install', { onProgress: channel })
}

export function dismissUpdate() {
  save({ dismissed: found })
  announce('')
}
