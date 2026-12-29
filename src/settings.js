import { useSyncExternalStore } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { t, textsOf } from './i18n.js'
import { getPrimeToken } from './ranks.js'
import { DEFAULT_OVERLAY, OVERLAY_TEXTS, cleanOverlay } from './overlayModel.js'

// Ajustes de la app, guardados en localStorage. El idioma vive en i18n.js, el token
// de Prime en ranks.js y el arranque con Windows en el registro (plugin autostart).
const KEY = 'rl-settings'
export const GAME_PORT = 49123 // el que trae puesto el juego
const DEFAULTS = {
  closeToTray: true,
  alwaysOnTop: false,
  refresh: 'balanced',
  showBoost: true,
  showCareer: true,
  showFeed: true,
  showSession: true,
  idleHours: 2, // sin jugar, para dar la sesión por terminada; 0 = nunca
  statsPort: GAME_PORT,
  overlay: DEFAULT_OVERLAY, // src/overlayModel.js
}
export const REFRESH_MS = { smooth: 100, balanced: 250, saver: 1000 }

// Con lo que haya guardado otra versión, o un archivo importado: lo que falte o no cuadre, de serie.
export function cleanSettings(saved) {
  const out = { ...DEFAULTS }
  for (const k of Object.keys(DEFAULTS)) if (saved[k] !== null && typeof saved[k] === typeof DEFAULTS[k]) out[k] = saved[k]
  out.overlay = cleanOverlay(out.overlay)
  if (!Object.hasOwn(REFRESH_MS, out.refresh)) out.refresh = DEFAULTS.refresh
  if (!(out.idleHours >= 0)) out.idleHours = DEFAULTS.idleHours
  if (!Number.isInteger(out.statsPort) || out.statsPort < 1 || out.statsPort > 65535) out.statsPort = GAME_PORT
  return out
}
function load() {
  let saved = {}
  try { saved = JSON.parse(localStorage.getItem(KEY)) || {} } catch { /* corrupto: valores por defecto */ }
  return cleanSettings(saved)
}

let settings = load()
const subs = new Set()

export const getSettings = () => settings
export const setSetting = (key, value) => setSettings({ [key]: value })
export function setSettings(patch) {
  settings = { ...settings, ...patch }
  try { localStorage.setItem(KEY, JSON.stringify(settings)) } catch { /* lleno */ }
  subs.forEach((f) => f())
}
export const useSettings = () => useSyncExternalStore((cb) => { subs.add(cb); return () => subs.delete(cb) }, getSettings)

// Pasa a Rust lo que le toca. Sin nadie mirando (ni overlay), basta con un lote por segundo.
export const pushPrefs = () => invoke('set_prefs', {
  prefs: {
    intervalMs: document.hidden && !settings.overlay.on ? REFRESH_MS.saver : REFRESH_MS[settings.refresh],
    port: settings.statsPort,
    closeToTray: settings.closeToTray,
    alwaysOnTop: settings.alwaysOnTop,
    trayOpen: t('tray.open'),
    trayQuit: t('tray.quit'),
    primeToken: getPrimeToken(),
    overlay: settings.overlay.on ? settings.overlay : null,
    overlayTexts: textsOf(OVERLAY_TEXTS),
  },
})
