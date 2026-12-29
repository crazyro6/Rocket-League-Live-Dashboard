// Qué enseña cada elemento del overlay y cuándo. Sin pantalla ni Tauri: lo usan el overlay
// de verdad (overlay.js), su editor en los ajustes y los tests.
import { t } from './i18n.js'
import { fmtClock, hasRankIcon, isBotId, rankOf, signed, streakOf } from './match.js'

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

// x, y: 0 pega el elemento a la izquierda o arriba y 1 a la derecha o abajo. size: 1 = 100 %.
// bg: opacidad del fondo; 0 = transparente.
export const newItem = (type) => ({ id: `e${Date.now().toString(36)}`, type, who: 'all', fields: FIELDS[type].filter((f) => !['boost', 'stats', 'graph'].includes(f)), x: 0.5, y: 0.5, size: 1, bg: 0.7 })

export const DEFAULT_OVERLAY = {
  on: false,
  menus: false,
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

// --- Cuándo sale ---
// flipped: el usuario ha pulsado la combinación. goal: ha habido un gol y no se ha reanudado.
export const isShown = (when, { flipped, goal }) => (when === 'always' ? !flipped : flipped || (when === 'goal' && goal))
export const pressKey = (when, state) => (when !== 'always' && isShown(when, state) ? { flipped: false, goal: false } : { ...state, flipped: !state.flipped })

// --- Qué enseña ---
// data: { match, profiles, me, playlistId, session, feed }. match es el último estado del
// juego, o null fuera de una partida. -> lo que hay que dibujar, o null si no hay nada.
export function buildModel(item, data) {
  const has = (f) => item.fields.includes(f)
  if (item.type === 'session') return sessionModel(has, data)
  if (!data.match) return null
  if (item.type === 'players') return playersModel(has, item.who, data)
  if (item.type === 'score') {
    const { Teams = [], TimeSeconds, bOvertime } = data.match.Game || {}
    const goals = (n) => Teams.find((x) => x.TeamNum === n)?.Score ?? 0
    return { type: 'score', blue: goals(0), orange: goals(1), clock: has('clock') ? (bOvertime ? '+' : '') + fmtClock(TimeSeconds) : '' }
  }
  if (item.type === 'feed' && data.feed?.length) {
    return { type: 'feed', rows: data.feed.slice(0, 4).map((e) => ({ icon: e.icon, team: e.teamNum, text: t(e.key, e.params), detail: e.detail })) }
  }
  return null
}

const iconOf = (tierValue) => (hasRankIcon(tierValue) ? tierValue : null)
const num = (v) => (typeof v === 'number' ? v : 0)

function playersModel(has, who, { match, profiles, me, playlistId }) {
  const all = (match.Players || []).filter((p) => p?.TeamNum === 0 || p?.TeamNum === 1)
  const mine = all.find((p) => p.PrimaryId === me)?.TeamNum
  const team = mine ?? 0
  const shown = all.filter((p) => ({ me: p.PrimaryId === me, team: p.TeamNum === mine, rivals: mine != null && p.TeamNum !== mine })[who] ?? true)
  if (!shown.length) return null
  const columns = [
    ...(has('mmr') ? ['MMR'] : []),
    ...(has('career') ? [t('prof.wins'), t('prof.goals'), t('ov.accuracy')] : []),
    ...(has('stats') ? [t('card.score'), t('stat.goals'), t('stat.assists'), t('stat.saves'), t('card.shotsLabel')] : []),
  ]
  const rows = shown.toSorted((a, b) => (b.TeamNum === team) - (a.TeamNum === team)).map((p) => {
    const bot = isBotId(p.PrimaryId)
    const profile = profiles[p.PrimaryId]
    const { tier, tierValue, division, mmr, career } = rankOf(profile, playlistId)
    const rank = bot ? t('card.bot') : profile === undefined ? '…' : profile === null ? t('card.noProfile') : tier || t('card.unranked')
    const big = (s) => s?.displayValue ?? '—'
    return {
      name: p.Name,
      team: p.TeamNum,
      me: who !== 'me' && !bot && p.PrimaryId === me,
      icon: has('rank') ? iconOf(tierValue) : null,
      sub: has('rank') ? [rank, division?.replace('Division', 'Div.')].filter(Boolean).join(' · ') : '',
      cells: [
        ...(has('mmr') ? [mmr ?? '—'] : []),
        ...(has('career') ? [big(career?.wins), big(career?.goals), career?.goalShotRatio ? `${big(career.goalShotRatio)}%` : '—'] : []),
        ...(has('stats') ? [num(p.Score), num(p.Goals), num(p.Assists), num(p.Saves), num(p.Shots)] : []),
      ].map(String),
      // Solo de tu equipo: el juego no envía el de los rivales.
      boost: has('boost') && p.TeamNum === team && typeof p.Boost === 'number' ? Math.max(0, Math.min(100, Math.round(p.Boost))) : null,
    }
  })
  return { type: 'players', columns, icons: has('rank') && rows.some((r) => r.icon != null), rows }
}

function sessionModel(has, { profiles, me, playlistId, session, match }) {
  // En partida, el modo que se juega; en los menús, el último jugado.
  const mode = match ? playlistId : session.mmrActivePlaylist ?? playlistId
  const track = session.mmrSession[mode]
  const { tier, tierValue, mmr } = rankOf(profiles[me], mode)
  const net = track ? track.current - track.start : 0
  const count = (r) => session.history.filter((m) => m.result === r).length
  const streak = streakOf(session.history)
  const series = session.mmrSeries[mode] || []
  return {
    type: 'session',
    icon: has('rank') ? iconOf(tierValue) : null,
    mmr: has('mmr') ? String(track?.current ?? mmr ?? '—') : '',
    net: has('net') ? { text: net ? signed(net) : '±0', sign: Math.sign(net) } : null,
    label: [{ 10: '1v1', 11: '2v2', 13: '3v3' }[mode], has('rank') && tier].filter(Boolean).join(' · '),
    record: has('record') ? [count('W'), count('L')] : null,
    streak: has('streak') && streak.count > 1 ? { text: t('session.streak', { n: streak.count, type: t(`result.${streak.type}`) }), sign: streak.type === 'W' ? 1 : -1 } : null,
    graph: has('graph') && series.length > 1 ? series : null,
  }
}
