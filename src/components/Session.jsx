import { memo } from 'react'
import Sparkline from './Sparkline'
import { t, getLang } from '../i18n'
import { PLAYLISTS, isMmrOld, isMmrPending, signed as fmtDelta, streakOf } from '../match'
import { resetSession, useLive } from '../live'

// Barra lateral de la sesión. Aparte y con memo: solo cambia al acabar una partida o
// moverse el MMR, así que no debe repintarse con cada estado del juego.
// `lang` solo está para repintar al cambiar de idioma.
export default memo(function Session({ now, onOpenHistory }) {
  const { history: sessionHistory, sessionStats, startedAt, mmrSession, mmrActivePlaylist, mmrSeries } = useLive('session')
  const wins = sessionHistory.filter((m) => m.result === 'W').length
  const losses = sessionHistory.filter((m) => m.result === 'L').length

  const activeMmr = mmrActivePlaylist != null ? mmrSession[mmrActivePlaylist] : null
  const mmrOld = !!activeMmr && isMmrOld(sessionHistory, mmrActivePlaylist, now)
  const mmrTotal = activeMmr ? activeMmr.current - activeMmr.start : 0
  const sessionPlaylistLabel = PLAYLISTS.find((p) => p.id === mmrActivePlaylist)?.label || ''
  const sign = (n) => (n > 0 ? 'pos' : n < 0 ? 'neg' : '')

  const { type: streakType, count: streakCount } = streakOf(sessionHistory)
  const totalGames = sessionHistory.length
  const decided = wins + losses
  const winRate = decided > 0 ? Math.round((wins / decided) * 100) : 0
  const shootingPct = sessionStats.shots > 0 ? Math.round((sessionStats.goals / sessionStats.shots) * 100) : 0
  const perGame = (n) => (totalGames > 0 ? (n / totalGames).toFixed(1) : '0.0')

  let bestWinStreak = 0
  let curWinRun = 0
  for (let i = sessionHistory.length - 1; i >= 0; i--) {
    const r = sessionHistory[i].result
    if (r === 'W') {
      curWinRun++
      if (curWinRun > bestWinStreak) bestWinStreak = curWinRun
    } else if (r === 'L') {
      curWinRun = 0
    }
  }

  const activeSeries = mmrActivePlaylist != null ? (mmrSeries[mmrActivePlaylist] || []) : []
  const mmrPeak = activeSeries.length ? Math.max(...activeSeries) : null
  const mmrFloor = activeSeries.length ? Math.min(...activeSeries) : null

  return (
    <aside className="session">
      <div className="session-head">
        <h2>{t('session.title')}</h2>
        <span className="muted">{t('session.since', { time: new Date(startedAt).toLocaleTimeString(getLang(), { hour: '2-digit', minute: '2-digit' }) })}</span>
        {totalGames > 0 && (
          <button type="button" className="btn" onClick={() => { if (window.confirm(t('session.confirm'))) resetSession() }}>
            {t('session.new')}
          </button>
        )}
      </div>

      <div className="hero-stats">
        <div className="hero" title={mmrOld ? t('session.pendingHelp') : undefined}>
          <span className="hero-label"><span>{t('session.mmr')} {sessionPlaylistLabel}</span>{mmrOld && <span className="pending-tag">{t('session.pending')}</span>}</span>
          {activeMmr ? (
            <>
              <span className={`hero-value ${mmrOld ? 'pending' : ''}`}>{activeMmr.current}</span>
              <span className={`hero-sub ${sign(mmrTotal)}`}>{fmtDelta(mmrTotal)} <em>{t('session.from', { n: activeMmr.start })}</em></span>
            </>
          ) : (
            <span className="hero-value dim">—</span>
          )}
        </div>
        <div className="hero">
          <span className="hero-label">{t('session.record')}</span>
          <span className="hero-value"><span className="pos">{wins}</span><span className="dim">–</span><span className="neg">{losses}</span></span>
          <span className="hero-sub">
            {decided > 0 ? `${winRate}%` : ''}
            {streakCount > 1 && <em className={streakType === 'W' ? 'pos' : 'neg'}> {t('session.streak', { n: streakCount, type: t(`result.${streakType}`) })}</em>}
          </span>
        </div>
      </div>

      {activeSeries.length >= 2 && (
        <div className="graph">
          <div className="graph-head"><span>{t('session.graph')}</span><span>{mmrFloor} – {mmrPeak}</span></div>
          <Sparkline values={activeSeries} />
        </div>
      )}

      {totalGames > 0 && (
        <div className="sstats">
          {[
            [t('stat.goals'), sessionStats.goals, `${perGame(sessionStats.goals)}/g`],
            [t('stat.assists'), sessionStats.assists, `${perGame(sessionStats.assists)}/g`],
            [t('stat.saves'), sessionStats.saves, `${perGame(sessionStats.saves)}/g`],
            [t('stat.shooting'), `${shootingPct}%`],
            [t('stat.demos'), sessionStats.demos],
            [t('stat.mvps'), sessionStats.mvps],
            [t('stat.bestStreak'), `${bestWinStreak}${t('result.W')}`],
          ].map(([label, value, sub]) => (
            <div key={label} className="sstat">
              <span>{label}</span>
              <b>{value}{sub && <em>{sub}</em>}</b>
            </div>
          ))}
        </div>
      )}

      <ul className="history">
        {totalGames > 0 ? (
          sessionHistory.slice(0, 25).map((m) => (
            <li key={m.id}>
              <span className={`pill ${m.result === 'W' ? 'win' : m.result === 'L' ? 'loss' : ''}`}>{m.result ? t(`result.${m.result}`) : '?'}</span>
              <span className="h-score">{m.blueScore}–{m.orangeScore}</span>
              <span className="muted">{PLAYLISTS.find((p) => p.id === m.playlistId)?.label}</span>
              <span className="muted h-time">{new Date(m.endedAt).toLocaleTimeString(getLang(), { hour: '2-digit', minute: '2-digit' })}</span>
              <b className={`h-delta ${sign(m.mmrDelta)}`}>
                {m.mmrDelta != null ? fmtDelta(m.mmrDelta) : isMmrPending(m, now) ? '…' : '—'}
              </b>
            </li>
          ))
        ) : (
          <li className="empty">{t('session.empty')}</li>
        )}
      </ul>
      <button type="button" className="btn wide" onClick={onOpenHistory}>{t('session.all')}</button>
    </aside>
  )
})
