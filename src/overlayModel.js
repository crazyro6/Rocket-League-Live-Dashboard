// Lo que se puede elegir del overlay. Con eso, Rust decide qué sale (core/src/overlay.rs) y lo
// pinta (src-tauri/src/draw.rs), también en el editor de los ajustes.

export const LAYERS = ['small', 'full']
export const WHEN = ['always', 'goal', 'key']
export const WHO = ['all', 'me', 'team', 'rivals']
// Lo que se puede poner o quitar de cada tipo de elemento.
export const FIELDS = {
  players: ['rank', 'mmr', 'career', 'stats', 'boost'],
  session: ['rank', 'mmr', 'net', 'record', 'streak', 'graph'],
  score: ['clock'],
  feed: [],
}
export const MIN_SIZE = 0.5
export const MAX_SIZE = 3

// x, y: 0 pega el elemento a la izquierda o arriba y 1 a la derecha o abajo. size: 1 = 100 %.
// bg: opacidad del fondo; 0 = transparente.
export const newItem = (type) => ({ id: `e${Date.now().toString(36)}`, type, who: 'all', fields: FIELDS[type].filter((f) => !['boost', 'stats', 'graph'].includes(f)), x: 0.5, y: 0.5, size: 1, bg: 0.7 })

export const DEFAULT_OVERLAY = {
  on: false,
  inMenus: true,
  small: {
    when: 'goal', // fijo le cuesta FPS y latencia al juego: hay que activarlo a sabiendas
    key: { modifiers: 1, vk: 80, label: 'Alt + P' },
    items: [{ id: 's1', type: 'session', who: 'me', fields: ['rank', 'mmr', 'net', 'record'], x: 0, y: 1, size: 1, bg: 0.6 }],
  },
  full: {
    when: 'goal',
    key: { modifiers: 1, vk: 79, label: 'Alt + O' },
    items: [
      { id: 'f1', type: 'players', who: 'all', fields: ['rank', 'mmr', 'career'], x: 0, y: 0.45, size: 1.3, bg: 0.8 },
      { id: 'f2', type: 'session', who: 'me', fields: ['rank', 'mmr', 'net', 'record', 'streak', 'graph'], x: 1, y: 0.45, size: 1.3, bg: 0.8 },
    ],
  },
}

// Lo guardado puede ser de otra versión o de un archivo importado: lo que no se entienda se quita
// o se deja como viene de serie. Si llegara así a Rust, apagaría el overlay entero.
export function cleanOverlay(saved) {
  const base = DEFAULT_OVERLAY
  const bool = (key) => (typeof saved?.[key] === 'boolean' ? saved[key] : base[key])
  return { on: bool('on'), inMenus: bool('inMenus'), small: cleanLayer(saved?.small, base.small), full: cleanLayer(saved?.full, base.full) }
}
const cleanLayer = (saved, base) => ({
  when: WHEN.includes(saved?.when) ? saved.when : base.when,
  key: isKey(saved?.key) ? { modifiers: saved.key.modifiers, vk: saved.key.vk, label: saved.key.label } : base.key,
  items: Array.isArray(saved?.items) ? saved.items.filter(isItem).map(cleanItem) : base.items,
})
const isKey = (key) => Number.isInteger(key?.modifiers) && key.modifiers >= 0 && key.modifiers < 16 && Number.isInteger(key.vk) && key.vk > 0 && key.vk < 256 && typeof key.label === 'string'
const isItem = (item) => Object.hasOwn(FIELDS, item?.type ?? '') && ['x', 'y', 'size', 'bg'].every((k) => Number.isFinite(item[k]))
const between = (v, min, max) => Math.min(max, Math.max(min, v))
const cleanItem = ({ id, type, who, fields, x, y, size, bg }) => ({
  id: String(id), type, who: WHO.includes(who) ? who : 'all',
  fields: FIELDS[type].filter((f) => Array.isArray(fields) && fields.includes(f)),
  x: between(x, 0, 1), y: between(y, 0, 1), size: between(size, MIN_SIZE, MAX_SIZE), bg: between(bg, 0, 1),
})

// Los textos (i18n.js) que Rust necesita para escribirlos en el overlay.
export const OVERLAY_TEXTS = [
  'card.bot', 'card.noProfile', 'card.score', 'card.shotsLabel', 'card.unranked',
  'feed.demolish', 'feed.epicsave', 'feed.goal', 'feed.goalAssist', 'feed.hattrick', 'feed.mvp', 'feed.playmaker', 'feed.save', 'feed.savior',
  'ov.accuracy', 'prof.goals', 'prof.wins', 'result.L', 'result.W', 'session.pending', 'session.streak', 'stat.assists', 'stat.goals', 'stat.saves',
]
