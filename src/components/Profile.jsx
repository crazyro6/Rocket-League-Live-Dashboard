import { useEffect, useState } from 'react'
import { t, getLang } from '../i18n'
import { choosePlayer, currentPlayer, loadProfile, useChosenPlayer } from '../profile'

const PLATFORMS = [['Epic', 'Epic'], ['Steam', 'Steam'], ['PS4', 'PlayStation'], ['XboxOne', 'Xbox']]
// En el orden en que se enseñan. Lo que no esté aquí (modos retirados) no sale.
const MODES = [[10, '1v1'], [11, '2v2'], [13, '3v3'], [61, '4v4'], [27, 'Hoops'], [28, 'Rumble'], [29, 'Dropshot'], [30, 'Snow Day'], [63, 'Heatseeker'], [0, null]]
const REWARDS = ['Bronze', 'Silver', 'Gold', 'Platinum', 'Diamond', 'Champion', 'Grand Champion', 'Supersonic Legend']
const REWARD_WINS = 10

const number = (n, digits = 0) => (n == null ? '—' : n.toLocaleString(getLang(), { minimumFractionDigits: digits, maximumFractionDigits: digits }))
const ratio = (a, b, digits = 2) => number(a != null && b ? a / b : null, digits)
const percent = (a, b) => (a != null && b ? `${ratio(a * 100, b, 1)}%` : '—')

// El formulario de «quién eres»: la primera vez en la pestaña y, después, en Ajustes.
export function PlayerForm({ onDone }) {
  const chosen = useChosenPlayer()
  const [platform, setPlatform] = useState(chosen?.platform || 'Epic')
  const [name, setName] = useState(chosen?.name || '')
  const [status, setStatus] = useState(null) // { kind, text }
  const save = async (e) => {
    e.preventDefault()
    setStatus({ kind: '', text: t('prof.searching') })
    try {
      await choosePlayer(platform, name.trim())
      setStatus({ kind: 'pos', text: t('prof.found') })
      onDone?.()
    } catch (err) {
      setStatus({ kind: 'neg', text: t(err.status === 404 ? 'prof.notFound' : 'prof.error') })
    }
  }
  return (
    <form onSubmit={save}>
      <div className="set-field">
        <select aria-label={t('prof.platform')} value={platform} onChange={(e) => setPlatform(e.target.value)}>
          {PLATFORMS.map(([v, text]) => <option key={v} value={v}>{text}</option>)}
        </select>
        <input type="text" aria-label={t('prof.name')} placeholder={t('prof.name')} autoComplete="off" spellCheck={false} maxLength={64} value={name} onChange={(e) => setName(e.target.value)} />
        <button type="submit" className="btn" disabled={!name.trim()}>{t('prof.save')}</button>
      </div>
      <p role="status" className={status?.kind}>{status?.text}</p>
    </form>
  )
}

function Tile({ name, value }) {
  return <div className="tile"><span>{name}</span><b>{value}</b></div>
}

function Mode({ mode: m, label }) {
  const streak = m.streak > 1 ? t('prof.winStreak', { n: m.streak }) : m.streak < -1 ? t('prof.lossStreak', { n: -m.streak }) : '—'
  return (
    <tr>
      <th scope="row"><img src={`${import.meta.env.BASE_URL}ranks/${m.tier}.png`} alt="" width="36" height="36" />{label}</th>
      <td>{m.tier ? m.rank : t('card.unranked')}{m.division && <span className="muted"> {t('prof.division', { n: m.division })}</span>}</td>
      <td className="num"><b>{number(m.mmr)}</b></td>
      <td className="num">{m.matches || '—'}</td>
      <td className={m.streak > 1 ? 'pos' : m.streak < -1 ? 'neg' : 'muted'}>{streak}</td>
    </tr>
  )
}

export default function Profile({ onChangePlayer }) {
  useChosenPlayer() // repinta si se cambia
  const player = currentPlayer()
  const id = player?.primaryId
  const [result, setResult] = useState(null) // { id, at, data } | { id, error }
  const [busy, setBusy] = useState(false)

  const load = (force) => {
    setBusy(true)
    return loadProfile(player, force).then((r) => ({ id, ...r }), (err) => ({ id, error: err })).finally(() => setBusy(false))
  }
  useEffect(() => {
    if (!id) return
    let alive = true
    loadProfile(currentPlayer()).then((r) => ({ id, ...r }), (err) => ({ id, error: err })).then((r) => alive && setResult(r))
    return () => { alive = false }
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

  const { data: p, error, at } = result?.id === id ? result : {}
  const errorText = error && t(error.status === 404 ? 'prof.notFound' : 'prof.error')
  if (!p) {
    return (
      <main className="waiting">
        <div className="waiting-title">{player.name}</div>
        <p className="muted" role="status">{errorText || t('prof.loading')}</p>
        {error && <div className="set-field"><button type="button" className="btn" disabled={busy} onClick={refresh}>{t('prof.retry')}</button><button type="button" className="btn" onClick={onChangePlayer}>{t('prof.change')}</button></div>}
      </main>
    )
  }

  const { Wins, Goals, Assists, Saves, Shots, MVPs } = p.stats
  const modes = MODES.map(([mode, label]) => ({ label: label || t('prof.casual'), mode: p.modes.find((m) => m.playlist === mode) })).filter((m) => m.mode)
  const next = REWARDS[p.reward.level]
  return (
    <main className="history-page profile">
      <div className="phead">
        <h2 translate="no">{p.club && <span className="muted">[{p.club.tag}] </span>}{p.name}</h2>
        {p.club && <span className="muted">{t('prof.club')} <span translate="no">{p.club.name}</span></span>}
        <span className="muted pat">{t('prof.at', { time: new Date(at).toLocaleTimeString(getLang(), { hour: '2-digit', minute: '2-digit' }) })}</span>
        <button type="button" className="btn" disabled={busy} onClick={refresh}>{t(busy ? 'prof.loading' : 'prof.refresh')}</button>
        <button type="button" className="btn" onClick={onChangePlayer}>{t('prof.change')}</button>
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
        <h3>{t('prof.modes')}</h3>
        <p>{t('prof.modesHelp')}</p>
        <div className="pscroll">
          <table className="pmodes">
            <thead><tr><th scope="col">{t('prof.mode')}</th><th scope="col">{t('prof.rank')}</th><th scope="col" className="num">MMR</th><th scope="col" className="num">{t('prof.matches')}</th><th scope="col">{t('prof.streak')}</th></tr></thead>
            <tbody>{modes.map((m) => <Mode key={m.mode.playlist} {...m} />)}</tbody>
          </table>
        </div>
      </section>

      <div className="pcols">
        <section className="hcard">
          <h3>{t('prof.averages')}</h3>
          <p>{t('prof.averagesHelp')}</p>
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
          <p>{p.reward.level ? t('prof.rewardNow', { level: REWARDS[p.reward.level - 1] }) : t('prof.rewardNone')}</p>
          {next && <>
            <div className="pbar" aria-hidden="true"><i style={{ width: `${Math.min(100, (p.reward.wins / REWARD_WINS) * 100)}%` }} /></div>
            <p className="muted">{t('prof.rewardNext', { n: Math.min(p.reward.wins, REWARD_WINS), total: REWARD_WINS, level: next })}</p>
          </>}
        </section>
      </div>
    </main>
  )
}
