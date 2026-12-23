import { memo, useEffect, useState } from 'react'
import { t, getLang } from '../i18n'
import { mmrPoints } from '../history'
import { useSessions } from '../sessions'
import ProfileMine from './ProfileMine'
import { choosePlayer, currentPlayer, loadProfile, playerKey, toggleFavorite, useChosenPlayer, useFavorites } from '../profile'

const PLATFORMS = [['Epic', 'Epic'], ['Steam', 'Steam'], ['PS4', 'PlayStation'], ['XboxOne', 'Xbox']]
// En el orden en que se enseñan. Lo que no esté aquí (modos retirados) no sale.
const MODES = [[10, '1v1'], [11, '2v2'], [13, '3v3'], [61, '4v4'], [27, 'Hoops'], [28, 'Rumble'], [29, 'Dropshot'], [30, 'Snow Day'], [63, 'Heatseeker'], [0, null]]
const REWARDS = ['Bronze', 'Silver', 'Gold', 'Platinum', 'Diamond', 'Champion', 'Grand Champion', 'Supersonic Legend']
const REWARD_WINS = 10

const number = (n, digits = 0) => (n == null ? '—' : n.toLocaleString(getLang(), { minimumFractionDigits: digits, maximumFractionDigits: digits, useGrouping: 'always' }))
const ratio = (a, b, digits = 2) => number(a != null && b ? a / b : null, digits)
const percent = (a, b) => (a != null && b ? `${ratio(a * 100, b, 1)}%` : '—')

function PlayerFields({ initial, label, action, onSubmit, children }) {
  const [platform, setPlatform] = useState(initial?.platform || 'Epic')
  const [name, setName] = useState(initial?.name || '')
  return (
    <form onSubmit={(e) => { e.preventDefault(); onSubmit(platform, name.trim()) }}>
      <div className="set-field">
        <select aria-label={t('prof.platform')} value={platform} onChange={(e) => setPlatform(e.target.value)}>
          {PLATFORMS.map(([v, text]) => <option key={v} value={v}>{text}</option>)}
        </select>
        <input type="text" aria-label={label} placeholder={label} autoComplete="off" spellCheck={false} maxLength={64} value={name} onChange={(e) => setName(e.target.value)} />
        <button type="submit" className="btn" disabled={!name.trim()}>{action}</button>
      </div>
      {children}
    </form>
  )
}

// «Quién eres»: la primera vez en la pestaña y, después, en Ajustes.
export function PlayerForm() {
  const [status, setStatus] = useState(null) // { kind, text }
  const save = async (platform, name) => {
    setStatus({ kind: '', text: t('prof.searching') })
    try {
      await choosePlayer(platform, name)
      setStatus({ kind: 'pos', text: t('prof.found') })
    } catch (err) {
      setStatus({ kind: 'neg', text: t(err.status === 404 ? 'prof.notFound' : 'prof.error') })
    }
  }
  return (
    <PlayerFields initial={useChosenPlayer()} label={t('prof.name')} action={t('prof.save')} onSubmit={save}>
      <p role="status" className={status?.kind}>{status?.text}</p>
    </PlayerFields>
  )
}

// Goles, asistencias y paradas, de todo lo que haces por el equipo.
function Shares({ parts }) {
  const total = parts.reduce((n, p) => n + p.value, 0)
  if (!total) return null
  return <>
    <div className="pshares" aria-hidden="true">{parts.map((p) => <i key={p.name} style={{ flexGrow: p.value, background: p.color }} />)}</div>
    <div className="legend">{parts.map((p) => <span key={p.name}><i style={{ background: p.color }} />{p.name} {percent(p.value, total)}</span>)}</div>
  </>
}

function Tile({ name, value }) {
  return <div className="tile"><span>{name}</span><b>{value}</b></div>
}

function Mode({ mode: m, label, best }) {
  const streak = m.streak > 1 ? t('prof.winStreak', { n: m.streak }) : m.streak < -1 ? t('prof.lossStreak', { n: -m.streak }) : '—'
  return (
    <tr>
      <th scope="row"><img src={`${import.meta.env.BASE_URL}ranks/${m.tier}.png`} alt="" width="36" height="36" />{label}</th>
      <td>{m.tier ? m.rank : t('card.unranked')}{m.division && <span className="muted"> {t('prof.division', { n: m.division })}</span>}</td>
      <td className="num"><b>{m.mmr}</b></td>
      {best && <td className="num">{best[m.playlist] ? Math.max(best[m.playlist], m.mmr) : '—'}</td>}
      <td className="num">{m.matches || '—'}</td>
      <td className={m.streak > 1 ? 'pos' : m.streak < -1 ? 'neg' : 'muted'}>{streak}</td>
    </tr>
  )
}

// viewed: otro jugador, { primaryId, name } desde su tarjeta o { platform, name } desde el buscador.
function Profile({ viewed, onView, onChangePlayer, onOpenHistory }) {
  useChosenPlayer() // repinta si se cambia
  const { sessions } = useSessions()
  const favorites = useFavorites()
  const player = viewed || currentPlayer()
  const id = player && playerKey(player)
  const [result, setResult] = useState(null) // { id, at, data } | { id, error }
  const [busy, setBusy] = useState(false)

  const load = (force) => {
    setBusy(true)
    return loadProfile(player, force).then((r) => ({ id, ...r }), (err) => ({ id, error: err })).finally(() => setBusy(false))
  }
  useEffect(() => {
    if (!id) return
    let alive = true
    loadProfile(viewed || currentPlayer()).then((r) => ({ id, ...r }), (err) => ({ id, error: err })).then((r) => alive && setResult(r))
    return () => { alive = false }
    // eslint-disable-next-line react-hooks/exhaustive-deps -- id ya dice de quién es
  }, [id])
  // Si falla al actualizar, se queda lo que había y se avisa.
  const refresh = () => load(true).then((r) => setResult((old) => (r.error && old?.data ? { ...old, error: r.error } : r)))

  if (!player) {
    return (
      <main className="waiting">
        <div className="waiting-title">{t('prof.who')}</div>
        <p className="muted">{t('prof.whoHelp')}</p>
        <PlayerForm />
      </main>
    )
  }

  const back = viewed
    ? <button type="button" className="btn" onClick={() => onView(null)}>{t('prof.mine')}</button>
    : <button type="button" className="btn" onClick={onChangePlayer}>{t('prof.change')}</button>
  const { data: p, error, at } = result?.id === id ? result : {}
  const favorite = !!p && favorites.some((f) => f.primaryId === p.playerId)
  const search = <>
    <PlayerFields key={id} label={t('prof.search')} action={t('prof.searchDo')} onSubmit={(platform, name) => onView({ platform, name })} />
    {favorites.length > 0 && (
      <div className="pfavs" role="group" aria-label={t('prof.favorites')}>
        <span className="muted">{t('prof.favorites')}</span>
        {favorites.map((f) => <button key={f.primaryId} type="button" className="btn" translate="no" aria-pressed={!!viewed && f.primaryId === (p?.playerId ?? viewed.primaryId)} onClick={() => onView(f)}>{f.name}</button>)}
      </div>
    )}
  </>
  const errorText = error && t(error.status === 404 ? 'prof.notFound' : 'prof.error')
  if (!p) {
    return (
      <main className="waiting">
        <div className="waiting-title">{player.name}</div>
        <p className="muted" role="status">{errorText || t('prof.loading')}</p>
        {error && <div className="set-field"><button type="button" className="btn" disabled={busy} onClick={refresh}>{t('prof.retry')}</button>{back}</div>}
        {error && search}
      </main>
    )
  }

  const { Wins, Goals, Assists, Saves, Shots, MVPs } = p.stats
  const modes = MODES.map(([mode, label]) => ({ label: label || t('prof.casual'), mode: p.modes.find((m) => m.playlist === mode) })).filter((m) => m.mode)
  // Tu máximo desde que usas la app: el juego no lo dice.
  const best = viewed ? null : mmrPoints(sessions).reduce((o, q) => ({ ...o, [q.playlistId]: Math.max(o[q.playlistId] || 0, q.mmr) }), {})
  const next = REWARDS[p.reward.level]
  return (
    <main className="history-page profile">
      {search}
      <div className="phead">
        <h2 translate="no">{p.club && <span className="muted">[{p.club.tag}] </span>}{p.name}</h2>
        {p.club && <span className="muted">{t('prof.club')} <span translate="no">{p.club.name}</span></span>}
        <span className="muted pat">{t('prof.at', { time: new Date(at).toLocaleTimeString(getLang(), { hour: '2-digit', minute: '2-digit' }) })}</span>
        <button type="button" className="btn" disabled={busy} onClick={refresh}>{t(busy ? 'prof.loading' : 'prof.refresh')}</button>
        {viewed && <button type="button" className="btn" aria-pressed={favorite} onClick={() => toggleFavorite({ primaryId: p.playerId, name: p.name })}><span aria-hidden="true">{favorite ? '★' : '☆'} </span>{t(favorite ? 'prof.favoriteOn' : 'prof.favoriteOff')}</button>}
        {back}
        <a className="btn" href={`https://rocketleague.tracker.network/rocket-league/profile/epic/${encodeURIComponent(p.name)}`} target="_blank" rel="noreferrer" aria-label={t('card.open', { name: p.name })}>{t('card.tracker')}<span aria-hidden="true"> ↗</span></a>
      </div>
      {error && <div className="notice warn" role="status">{errorText}</div>}

      <div className="tiles">
        <Tile name={t('prof.wins')} value={number(Wins)} />
        <Tile name={t('prof.goals')} value={number(Goals)} />
        <Tile name={t('prof.assists')} value={number(Assists)} />
        <Tile name={t('prof.saves')} value={number(Saves)} />
        <Tile name={t('prof.shots')} value={number(Shots)} />
        <Tile name={t('prof.mvps')} value={number(MVPs)} />
      </div>

      <section className="hcard">
        <h3>{t(viewed ? 'prof.modesOther' : 'prof.modes')}</h3>
        <p>{t('prof.modesHelp')} {best && t('prof.bestHelp')}</p>
        <div className="pscroll">
          <table className="pmodes">
            <thead><tr><th scope="col">{t('prof.mode')}</th><th scope="col">{t('prof.rank')}</th><th scope="col" className="num">MMR</th>{best && <th scope="col" className="num">{t('prof.best')}</th>}<th scope="col" className="num">{t('prof.matches')}</th><th scope="col">{t('prof.streak')}</th></tr></thead>
            <tbody>{modes.map((m) => <Mode key={m.mode.playlist} best={best} {...m} />)}</tbody>
          </table>
        </div>
      </section>

      {!viewed && <ProfileMine sessions={sessions} onOpenHistory={onOpenHistory} />}

      <div className="pcols">
        <section className="hcard">
          <h3>{t(viewed ? 'prof.averagesOther' : 'prof.averages')}</h3>
          <p>{t('prof.averagesHelp')}</p>
          <Shares parts={[{ name: t('prof.goals'), value: Goals || 0, color: '#c98500' }, { name: t('prof.assists'), value: Assists || 0, color: '#9085e9' }, { name: t('prof.saves'), value: Saves || 0, color: '#0fa292' }]} />
          <dl className="pavg">
            <div><dt>{t('prof.accuracy')}</dt><dd>{percent(Goals, Shots)}</dd></div>
            <div><dt>{t('prof.mvpRate')}</dt><dd>{percent(MVPs, Wins)}</dd></div>
            <div><dt>{t('prof.goalsPerWin')}</dt><dd>{ratio(Goals, Wins)}</dd></div>
            <div><dt>{t('prof.assistsPerWin')}</dt><dd>{ratio(Assists, Wins)}</dd></div>
            <div><dt>{t('prof.savesPerWin')}</dt><dd>{ratio(Saves, Wins)}</dd></div>
            <div><dt>{t('prof.shotsPerWin')}</dt><dd>{ratio(Shots, Wins)}</dd></div>
          </dl>
        </section>
        <section className="hcard">
          <h3>{t('prof.rewards')}</h3>
          <p>{p.reward.level ? t(viewed ? 'prof.rewardNowOther' : 'prof.rewardNow', { level: REWARDS[p.reward.level - 1] }) : t('prof.rewardNone')}</p>
          {next && <>
            <div className="pbar" aria-hidden="true"><i style={{ width: `${Math.min(100, (p.reward.wins / REWARD_WINS) * 100)}%` }} /></div>
            <p className="muted">{t('prof.rewardNext', { n: Math.min(p.reward.wins, REWARD_WINS), total: REWARD_WINS, level: next })}</p>
          </>}
        </section>
      </div>
    </main>
  )
}

// En una partida, App se repinta varias veces por segundo; esto no.
export default memo(Profile)
