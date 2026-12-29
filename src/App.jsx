import { useState, useEffect } from 'react'
import './App.css'
import Scoreboard from './components/Scoreboard'
import PlayerCard from './components/PlayerCard'
import Session from './components/Session'
import Feed from './components/Feed'
import History from './components/History'
import Profile from './components/Profile'
import Settings from './components/Settings'
import DemoPanel from './components/DemoPanel'
import { DEMO } from './demo'
import { t, useLang } from './i18n'
import { useSettings, pushPrefs } from './settings'
import { chooseMe, forgetMe, pushLivePrefs, resetSession, startLive, useLive } from './live'
import { checkOnOpen, useUpdate } from './updates'
import { closeWelcome, useWelcomeStep } from './welcome'
import Welcome from './components/Welcome'
import UpdateNotice from './components/UpdateNotice'
import { PLAYLISTS, isBotId } from './match'
import { refreshOverlay, setOverlayPlaylist, startOverlay } from './overlay'

// The bars glide from one reading to the next in ~30 steps a second. A continuous
// transition looks the same and costs three times as much: it redraws at the
// monitor's rate. The glide is short because all of it is delay on top of the reading's.
// The last one, one reading per second, just jumps.
const BOOST_MOTION = { smooth: 'transform 100ms steps(3)', balanced: 'transform 100ms steps(3)', saver: 'none' }

function App() {
  const [view, setView] = useState('match') // match | profile | history | settings
  const [settingsSection, setSettingsSection] = useState('general')
  const [viewed, setViewed] = useState(null) // otro jugador, en la pestaña Perfil
  const show = (v, section = 'general') => { setSettingsSection(section); setViewed(null); setView(v) }
  const [changePlayer] = useState(() => () => show('settings', 'profile'))
  const [openProfile] = useState(() => (who) => { setViewed(who); setView('profile') }) // stable, for memo
  const matchData = useLive('state')
  const connected = useLive('connected')
  const { number: matchNumber, live: playing, playlist: detectedPlaylistId } = useLive('game')
  const myPrimaryId = useLive('me').primaryId
  const trackerProfiles = useLive('profiles')
  const eventFeed = useLive('feed')
  const { limitedUntil, primeError } = useLive('source')
  const debugInfo = useLive('log').map(({ at, text }) => `${new Date(at).toLocaleTimeString()}: ${text}`)
  // Coarse clock so "pending MMR" expiry and the rate-limit notice refresh.
  const lang = useLang() // re-render on language change
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 15000)
    return () => clearInterval(t)
  }, [])
  const settings = useSettings()
  const update = useUpdate()
  const welcomeStep = useWelcomeStep()
  useEffect(() => { if (!DEMO) checkOnOpen() }, [])
  useEffect(() => { startOverlay().catch((err) => console.warn('overlay:', err)) }, [])
  useEffect(() => {
    // pushPrefs goes last: when the app starts with Windows, Rust closes this window as soon as it has them.
    startLive().then(pushLivePrefs).catch((err) => console.warn('live:', err)).then(pushPrefs)
    refreshOverlay()
    document.addEventListener('visibilitychange', pushPrefs)
    return () => document.removeEventListener('visibilitychange', pushPrefs)
  }, [settings, lang])
  // Playlist shown in the rank cards: the detected one, unless the user picked another tab for this match.
  const [pick, setPick] = useState({ match: 0, id: null })
  const setPlaylistPick = (id) => setPick({ match: matchNumber, id })
  const selectedPlaylistId = (pick.match === matchNumber ? pick.id : null) ?? detectedPlaylistId ?? 11
  const [openHistory] = useState(() => () => setView('history')) // stable, for memo
  useEffect(() => setOverlayPlaylist(selectedPlaylistId), [selectedPlaylistId])
  const limited = limitedUntil > now
  const limitedMins = Math.max(1, Math.ceil((limitedUntil - now) / 60000))

  const players = matchData?.Players || []
  const myTeam = players.find((p) => p?.PrimaryId === myPrimaryId)?.TeamNum
  // Boost is a spectator-only field: only your own team has it (see CLAUDE.md).
  const boostTeam = myTeam === 0 || myTeam === 1 ? myTeam : players.find((p) => typeof p?.Boost === 'number')?.TeamNum

  const renderTeam = (teamNum) => (
    <div className={`team ${teamNum === 0 ? 'blue' : 'orange'}`}>
      {players
        .filter((p) => p?.TeamNum === teamNum)
        .map((p) => (
          <PlayerCard
            key={p.PrimaryId || p.Name}
            player={p}
            profile={trackerProfiles[p.PrimaryId]}
            playlistId={selectedPlaylistId}
            isMe={!!p.PrimaryId && p.PrimaryId === myPrimaryId}
            onSelectMe={chooseMe}
            onProfile={openProfile}
            showBoost={settings.showBoost && boostTeam != null && p.TeamNum === boostTeam}
            showCareer={settings.showCareer}
            limited={limited}
            lang={lang}
            isBot={isBotId(p.PrimaryId)}
          />
        ))}
    </div>
  )

  const setupLink = <a href={t('setup.url')} target="_blank" rel="noreferrer">{t('setup.link')}</a>
  const connLabel = t(connected ? (matchData ? 'conn.live' : 'conn.connected') : 'conn.connecting')

  if (welcomeStep) {
    return (
      <div className="app">
        <header className="topbar welcome-top">
          <h1 className="brand"><img src="/logo.svg" alt="" width="26" height="26" />RL Match <b>Pulse</b></h1>
          {welcomeStep !== 'lang' && <button type="button" className="btn" onClick={() => { setView('match'); closeWelcome() }}>{t('wel.skip')}</button>}
        </header>
        <Welcome step={welcomeStep} lang={lang} connected={connected} port={settings.statsPort} />
      </div>
    )
  }

  return (
    <div className="app" style={{ '--boost': BOOST_MOTION[settings.refresh] }}>
      {DEMO && <DemoPanel />}
      <header className="topbar">
        <h1 className="brand"><img src="/logo.svg" alt="" width="26" height="26" />RL Match <b>Pulse</b></h1>
        <div className="tabs-slot">
        {matchData && view === 'match' && (
          <div className="tabs" role="group" aria-label={t('tabs.label')}>
            {PLAYLISTS.map((p) => (
              <button
                key={p.id}
                type="button"
                aria-pressed={selectedPlaylistId === p.id}
                className={selectedPlaylistId === p.id ? 'tab active' : 'tab'}
                onClick={() => setPlaylistPick(p.id === detectedPlaylistId ? null : p.id)}
                title={p.id === detectedPlaylistId ? t('tabs.detected') : ''}
              >
                {p.label}
              </button>
            ))}
          </div>
        )}
        </div>
        <div className="topbar-right">
          <nav className="tabs" aria-label={t('nav.label')}>
            {['match', 'profile', 'history', 'settings'].map((v) => (
              <button key={v} type="button" className={v === view ? 'tab active' : 'tab'} aria-current={v === view ? 'page' : undefined} onClick={() => show(v)}>{t(`nav.${v}`)}</button>
            ))}
          </nav>
          <div className={`conn ${connected ? 'connected' : 'connecting'}`}><i />{connLabel}</div>
        </div>
      </header>

      {update && <UpdateNotice key={update} version={update} playing={playing} />}
      {primeError && <div className="notice warn" role="status">{t('notice.prime', { msg: primeError })}</div>}
      {limited && (
        <div className="notice warn" role="status">
          {t('notice.limited', { mins: limitedMins })}
        </div>
      )}

      {view === 'match' && matchData && !connected && <div className="notice info" role="status">{t('notice.offline')} {setupLink}</div>}

      {view === 'settings' ? (
        <Settings initialSection={settingsSection} settings={settings} myPrimaryId={myPrimaryId} log={debugInfo} connLabel={connLabel} onReset={() => resetSession(true)} onForgetMe={forgetMe} onClose={() => setView('match')} />
      ) : view === 'profile' ? (
        <Profile viewed={viewed} onView={setViewed} onChangePlayer={changePlayer} onOpenHistory={openHistory} />
      ) : view === 'history' ? (
        <History />
      ) : matchData ? (
        <main className={settings.showSession ? 'layout' : 'layout solo'}>
          <section className="live">
            <Scoreboard game={matchData.Game} playlistLabel={PLAYLISTS.find((p) => p.id === detectedPlaylistId)?.label} lang={lang} />
            <div className="teams">
              {renderTeam(0)}
              {renderTeam(1)}
            </div>
            {settings.showFeed && eventFeed.length > 0 && <Feed eventFeed={eventFeed} lang={lang} />}
          </section>
          {settings.showSession && (
            <Session now={now} lang={lang} onOpenHistory={openHistory} />
          )}
        </main>
      ) : (
        <main className="waiting">
          <div className="waiting-title">{t(connected ? 'wait.connected' : 'wait.connecting')}</div>
          <p className="muted">{t('wait.help')}</p>
          {!connected && <p className="setup">{setupLink}</p>}
          {!DEMO && <a className="btn demo-link" href="?demo">{t('wait.demo')}</a>}
          <details className="debug">
            <summary>{t('wait.log')}</summary>
            {debugInfo.map((info, idx) => (
              <div key={idx}>{info}</div>
            ))}
          </details>
        </main>
      )}
    </div>
  )
}

export default App
