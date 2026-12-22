import { useState } from 'react'
import { t, getLang } from '../i18n'
import { PLAYLISTS } from '../session'
import { useSessions, deleteSession } from '../sessions'
import { filterSessions, matchTime, mmrPoints, playtime, summarize } from '../history'
import { ColumnChart, LineChart } from './Charts'

const DAY = 24 * 60 * 60 * 1000
const RANGES = [7, 30, 90, 0] // días; 0 = todo

const fmt = (at, options) => new Date(at).toLocaleString(getLang(), options)
const day = (at) => fmt(at, { day: 'numeric', month: 'short' })
const fullDay = (at) => fmt(at, { weekday: 'long', day: 'numeric', month: 'long' })
const hour = (at) => fmt(at, { hour: '2-digit', minute: '2-digit' })
const duration = (ms) => {
  const min = Math.round(ms / 60000)
  return min < 60 ? `${min} min` : `${Math.floor(min / 60)} h ${String(min % 60).padStart(2, '0')}`
}
const signed = (n) => (n == null ? '—' : n > 0 ? `+${n}` : String(n))
const tone = (n) => (n > 0 ? 'pos' : n < 0 ? 'neg' : '')
const label = (id) => PLAYLISTS.find((p) => p.id === id)?.label || t('hist.otherMode')

function Tile({ name, value, sub, className }) {
  return <div className="tile"><span>{name}</span><b className={className}>{value}</b><em>{sub}</em></div>
}

function Card({ title, note, legend, children }) {
  return (
    <section className="hcard">
      <h3>{title}</h3>
      {note && <p>{note}</p>}
      {legend?.length > 1 && <div className="legend">{legend.map((s) => <span key={s.id}><i style={{ background: s.color }} />{s.label}</span>)}</div>}
      {children}
    </section>
  )
}

function SessionRow({ session: s, open, onToggle }) {
  const sum = summarize([s])
  const modes = PLAYLISTS.filter((p) => s.matches.some((m) => m.playlistId === p.id))
  return (
    <li id={`session-${s.id}`}>
      <button type="button" className="srow" aria-expanded={open} onClick={onToggle}>
        <span className="sday">{fullDay(s.startedAt)}</span>
        <span>{hour(s.startedAt)}–{hour(s.endedAt)}</span>
        <span>{duration(sum.time)}</span>
        <span>{t('hist.games', { n: sum.games })}</span>
        <span><b className="pos">{sum.wins}</b>–<b className="neg">{sum.losses}</b></span>
        <b className={tone(sum.mmr)}>{signed(sum.mmr)}</b>
      </button>
      {open && (
        <div className="sdetail">
          <p>
            {modes.map((p) => {
              const deltas = summarize([{ matches: s.matches.filter((m) => m.playlistId === p.id) }])
              const end = s.matches.findLast((m) => m.playlistId === p.id && m.mmr != null)?.mmr
              return <span key={p.id}><b>{p.label}</b> {deltas.wins}–{deltas.losses}{end != null && ` · ${end} MMR (${signed(deltas.mmr)})`}</span>
            })}
            <span>{t('hist.line', { goals: sum.goals, assists: sum.assists, saves: sum.saves, mvps: sum.mvps })}</span>
          </p>
          <table>
            <tbody>
              {s.matches.map((m) => (
                <tr key={m.id}>
                  <td><span className={`pill ${m.result === 'W' ? 'win' : m.result === 'L' ? 'loss' : ''}`}>{m.result ? t(`result.${m.result}`) : '?'}</span></td>
                  <td>{m.blueScore}–{m.orangeScore}</td>
                  <td>{label(m.playlistId)}</td>
                  <td>{hour(m.endedAt)}</td>
                  <td>{matchTime(m) ? duration(matchTime(m)) : ''}</td>
                  <td>{m.mmr ?? ''}</td>
                  <td className={tone(m.mmrDelta)}>{signed(m.mmrDelta)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <button type="button" className="btn" onClick={() => window.confirm(t('hist.deleteConfirm')) && deleteSession(s.id)}>{t('hist.delete')}</button>
        </div>
      )}
    </li>
  )
}

export default function History() {
  const { sessions, ready, error } = useSessions()
  const [days, setDays] = useState(30)
  const [mode, setMode] = useState(null)
  const [openId, setOpenId] = useState(null)
  const [until] = useState(() => Date.now())

  if (error) return <main className="history-page"><div className="notice error" role="alert">{t('hist.error', { msg: error })}</div></main>
  if (!ready) return null
  if (!sessions.length) return <main className="waiting"><div className="waiting-title">{t('hist.empty')}</div><p className="muted">{t('hist.emptyHelp')}</p></main>

  const since = days ? until - days * DAY : 0
  const list = filterSessions(sessions, { since, playlistId: mode })
  const sum = summarize(list)
  const before = days ? summarize(filterSessions(sessions, { since: since - days * DAY, until: since, playlistId: mode })) : null
  const span = list.reduce((n, s) => n + s.endedAt - s.startedAt, 0)

  const points = mmrPoints(list)
  // Con varios modos, cada uno va a su altura (700, 1100…) y juntos no se aprecia nada:
  // se dibuja cuánto ha cambiado cada uno desde el inicio del periodo.
  const present = PLAYLISTS.filter((p) => points.some((q) => q.playlistId === p.id))
  const relative = present.length > 1
  const start = Object.fromEntries(present.map((p) => {
    const first = points.find((q) => q.playlistId === p.id)
    return [p.id, relative ? first.mmr - (first.delta || 0) : 0]
  }))
  const series = present.map((p) => ({ ...p, points: points.filter((q) => q.playlistId === p.id).map((q) => ({ i: q.i, value: q.mmr - start[p.id] })) }))
  const { unit, buckets } = playtime(list, since || list[0]?.startedAt || until, until)
  const totals = list.map((s) => summarize([s]))
  const withMmr = list.map((s, i) => ({ s, mmr: totals[i].mmr })).filter((x) => x.mmr != null)
  const best = withMmr.reduce((a, b) => (!a || b.mmr > a.mmr ? b : a), null)
  const worst = withMmr.reduce((a, b) => (!a || b.mmr < a.mmr ? b : a), null)

  const openSession = (id) => {
    setOpenId(id)
    setTimeout(() => document.getElementById(`session-${id}`)?.scrollIntoView({ block: 'center' }))
  }
  const versus = (now, prev, text) => (before?.games ? t('hist.before', { diff: `${now >= prev ? '+' : '−'}${text(Math.abs(now - prev))}`, days }) : '')

  return (
    <main className="history-page">
      <div className="hfilters">
        <div className="tabs" role="group" aria-label={t('hist.range')}>
          {RANGES.map((d) => <button key={d} type="button" className={d === days ? 'tab active' : 'tab'} aria-pressed={d === days} onClick={() => setDays(d)}>{d ? t('hist.days', { n: d }) : t('hist.all')}</button>)}
        </div>
        <div className="tabs" role="group" aria-label={t('hist.mode')}>
          {[{ id: null, label: t('hist.allModes') }, ...PLAYLISTS].map((p) => <button key={p.id} type="button" className={p.id === mode ? 'tab active' : 'tab'} aria-pressed={p.id === mode} onClick={() => setMode(p.id)}>{p.label}</button>)}
        </div>
      </div>

      {!list.length ? <p className="muted">{t('hist.nothing')}</p> : <>
        <div className="tiles">
          <Tile name={t('hist.time')} value={duration(sum.time)} sub={versus(sum.time, before?.time, duration) || t('hist.span', { time: duration(span) })} />
          <Tile name={t('hist.gamesTitle')} value={sum.games} sub={t('hist.sessions', { n: sum.sessions })} />
          <Tile name={t('hist.winRate')} value={sum.winRate == null ? '—' : `${sum.winRate}%`} sub={versus(sum.winRate, before?.winRate, (n) => `${n} pts`) || `${sum.wins}–${sum.losses}`} />
          <Tile name={t('hist.mmr')} value={signed(sum.mmr)} className={tone(sum.mmr)} sub={best && best.mmr > 0 ? t('hist.best', { mmr: signed(best.mmr), day: day(best.s.startedAt) }) : ''} />
        </div>

        {series.length > 0 ? <>
          <Card title={t(relative ? 'hist.mmrChange' : 'hist.mmrChart')} note={t(relative ? 'hist.mmrChangeHelp' : 'hist.mmrChartHelp')} legend={series}>
            <LineChart series={series} format={relative ? signed : String} labels={points.map((p) => day(p.at))} label={t('hist.mmrChart')} tip={(i) => {
              const p = points[i]
              return <><b>{p.mmr}</b> <span className={tone(p.delta)}>{signed(p.delta)}</span><small>{label(p.playlistId)} · {day(p.at)}, {hour(p.at)}</small>{relative && <small>{t('hist.sinceStart', { n: signed(p.mmr - start[p.playlistId]) })}</small>}</>
            }} />
          </Card>
          <Card title={t('hist.perSession')} note={worst && worst.mmr < 0 ? t('hist.perSessionWorst', { mmr: worst.mmr, day: day(worst.s.startedAt) }) : t('hist.perSessionHelp')}>
            <ColumnChart values={totals.map((x) => x.mmr || 0)} labels={list.map((s) => day(s.startedAt))} label={t('hist.perSession')} format={signed}
              color={(v) => (v > 0 ? 'var(--pos)' : 'var(--neg)')} onPick={(i) => openSession(list[i].id)}
              tip={(i) => <><b>{signed(totals[i].mmr)}</b><small>{fullDay(list[i].startedAt)}</small><small>{totals[i].wins}–{totals[i].losses} · {duration(totals[i].time)}</small></>} />
          </Card>
        </> : <Card title={t('hist.mmrChart')}><p>{t('hist.noMmr')}</p></Card>}

        <Card title={t(`hist.timeBy.${unit}`)}>
          <ColumnChart values={buckets.map((b) => b.time)} labels={buckets.map((b) => (unit === 'month' ? fmt(b.start, { month: 'short', year: '2-digit' }) : day(b.start)))} label={t(`hist.timeBy.${unit}`)}
            unit={60000} steps={[1, 2, 3, 6]} format={(v) => (v ? duration(v) : '0')} color={() => 'var(--time)'}
            tip={(i) => <><b>{duration(buckets[i].time)}</b><small>{unit === 'month' ? fmt(buckets[i].start, { month: 'long', year: 'numeric' }) : unit === 'week' ? t('hist.week', { day: day(buckets[i].start) }) : fullDay(buckets[i].start)}</small><small>{t('hist.games', { n: buckets[i].games })}</small></>} />
        </Card>

        <Card title={t('hist.list')}>
          <ul className="slist">
            {list.toReversed().map((s) => <SessionRow key={s.id} session={s} open={openId === s.id} onToggle={() => setOpenId(openId === s.id ? null : s.id)} />)}
          </ul>
        </Card>
      </>}
    </main>
  )
}
