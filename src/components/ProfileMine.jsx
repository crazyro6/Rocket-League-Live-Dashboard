import { useState } from 'react'
import { t, getLang } from '../i18n'
import { PLAYLISTS } from '../session'
import { mmrPoints } from '../history'
import { LineChart } from './Charts'

// Lo que solo se sabe de ti, porque lo ha apuntado la app: MMR partida a partida y últimas partidas.
const RECENT = 10
const day = (at) => new Date(at).toLocaleString(getLang(), { day: 'numeric', month: 'short' })
const when = (at) => new Date(at).toLocaleString(getLang(), { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })
const signed = (n) => (n == null ? '' : n > 0 ? `+${n}` : String(n))
const tone = (n) => (n > 0 ? 'pos' : n < 0 ? 'neg' : '')

export default function ProfileMine({ sessions, onOpenHistory }) {
  const matches = sessions.flatMap((s) => s.matches)
  const points = mmrPoints(sessions)
  const modes = PLAYLISTS.filter((p) => points.some((q) => q.playlistId === p.id))
  const [picked, setPicked] = useState(null)
  const mode = modes.find((p) => p.id === (picked ?? points.at(-1)?.playlistId))
  const line = points.filter((q) => q.playlistId === mode?.id)
  return <>
    <section className="hcard">
      <div className="phead">
        <h3>{t('prof.mmr')}</h3>
        {modes.length > 1 && (
          <div className="tabs pat" role="group" aria-label={t('hist.mode')}>
            {modes.map((p) => <button key={p.id} type="button" className={p === mode ? 'tab active' : 'tab'} aria-pressed={p === mode} onClick={() => setPicked(p.id)}>{p.label}</button>)}
          </div>
        )}
      </div>
      {line.length > 1
        ? <LineChart series={[{ ...mode, points: line.map((q, i) => ({ i, value: q.mmr })) }]} labels={line.map((q) => day(q.at))} label={t('prof.mmr')}
            tip={(i) => <><b>{line[i].mmr}</b> <span className={tone(line[i].delta)}>{signed(line[i].delta)}</span><small>{when(line[i].at)}</small></>} />
        : <p>{t('prof.mmrEmpty')}</p>}
    </section>
    {matches.length > 0 && (
      <section className="hcard">
        <div className="phead"><h3>{t('prof.recent')}</h3><button type="button" className="btn pat" onClick={onOpenHistory}>{t('prof.allMatches')}</button></div>
        <div className="pscroll">
          <table className="pmodes">
            <thead><tr><th scope="col">{t('prof.result')}</th><th scope="col">{t('prof.mode')}</th><th scope="col">{t('prof.when')}</th><th scope="col">{t('prof.goals')} / {t('prof.assists')} / {t('prof.saves')}</th><th scope="col" className="num">MMR</th></tr></thead>
            <tbody>
              {matches.slice(-RECENT).toReversed().map((m) => (
                <tr key={m.id}>
                  <td><span className={`pill ${m.result === 'W' ? 'win' : m.result === 'L' ? 'loss' : ''}`}>{m.result ? t(`result.${m.result}`) : '?'}</span> {m.blueScore}–{m.orangeScore}</td>
                  <td>{PLAYLISTS.find((p) => p.id === m.playlistId)?.label || t('hist.otherMode')}</td>
                  <td>{when(m.endedAt)}</td>
                  <td>{m.stats.goals} / {m.stats.assists} / {m.stats.saves}</td>
                  <td className="num">{m.mmr ?? '—'} <span className={tone(m.mmrDelta)}>{signed(m.mmrDelta)}</span></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
    )}
  </>
}
