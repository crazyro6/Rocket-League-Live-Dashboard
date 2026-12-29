import { useEffect, useRef, useState } from 'react'
import { LANGS, getLang, setLang, t } from '../i18n'
import { STEPS, closeWelcome, goToStep } from '../welcome'
import { demoProfile } from '../demo'
import { useChosenPlayer } from '../profile'
import { PlayerForm } from './Profile'
import PlayerCard from './PlayerCard'
import { GAME_PORT } from '../settings'

const GAME_FILE = 'TAGame\\Config\\DefaultStatsAPI.ini'
const USER_FILE = 'My Games\\Rocket League\\TAGame\\Config\\TAStatsAPI.ini'
const EXAMPLE = { Name: 'RocketFan', PrimaryId: 'Epic|RocketFan|0', TeamNum: 0, Score: 486, Goals: 2, Assists: 1, Saves: 3, Shots: 4, Boost: 72 }
const EXAMPLE_PROFILE = demoProfile(EXAMPLE.Name)

function Copy({ text }) {
  const [done, setDone] = useState(false)
  useEffect(() => {
    if (!done) return
    const timer = setTimeout(() => setDone(false), 2000)
    return () => clearTimeout(timer)
  }, [done])
  // Si Windows no deja copiar, el texto se puede seleccionar.
  const copy = () => navigator.clipboard.writeText(text).then(() => setDone(true), () => {})
  return (
    <div className="wcode">
      <pre translate="no">{text}</pre>
      <button type="button" className="btn" onClick={copy}><span role="status">{t(done ? 'wel.copied' : 'wel.copy')}</span></button>
    </div>
  )
}

// Sin botón de copiar: la línea ya está en el archivo, y pegada quedaría repetida.
const Line = ({ children }) => <div className="wcode"><pre translate="no">{children}</pre></div>

// En los dos idiomas: aún no se sabe cuál entiende quien lo lee.
function Lang({ onNext }) {
  const pick = (lang) => { setLang(lang); onNext() }
  return <>
    <img className="wlogo" src="/logo.svg" alt="" width="72" height="72" />
    <h2 tabIndex={-1}><span lang="es">Elige tu idioma</span><span lang="en">Choose your language</span></h2>
    <div className="wlangs">
      {LANGS.map(([lang, name]) => (
        <button key={lang} type="button" lang={lang} className={lang === getLang() ? 'btn on' : 'btn'} aria-pressed={lang === getLang()} onClick={() => pick(lang)}>{name}</button>
      ))}
    </div>
  </>
}

function Game({ connected, port }) {
  return <>
    <h2 tabIndex={-1}>{t('wel.game')}</h2>
    <p className="wlead">{t('wel.game.help')}</p>
    <ol className="wsteps">
      <li><p>{t('wel.game.1')}</p><Copy text={GAME_FILE} />
        <details><summary>{t('wel.game.where')}</summary><p>{t('wel.game.epic')}</p><p>{t('wel.game.steam')}</p></details></li>
      <li><p>{t('wel.game.2')}</p><Line>PacketSendRate=30</Line>
        {port !== GAME_PORT && <><p>{t('wel.game.port')}</p><Line>Port={port}</Line></>}</li>
      <li><p>{t('wel.game.3')}</p>
        <div role="status" className={`conn ${connected ? 'connected' : 'connecting'}`}><i />{t(connected ? 'wel.game.on' : 'wel.game.off')}</div>
        {!connected && <details><summary>{t('wel.game.fail')}</summary><p>{t('wel.game.user')}</p><Copy text={USER_FILE} /></details>}</li>
    </ol>
  </>
}

function Player() {
  return <>
    <h2 tabIndex={-1}>{t('prof.who')}</h2>
    <p className="wlead">{t('wel.player.help')}</p>
    <PlayerForm />
  </>
}

function Tour({ lang }) {
  return <>
    <h2 tabIndex={-1}>{t('wel.tour')}</h2>
    <p className="wlead">{t('wel.tour.help')}</p>
    <div className="wcard" inert aria-hidden="true">
      <PlayerCard player={EXAMPLE} profile={EXAMPLE_PROFILE} playlistId={11} isMe showBoost showCareer lang={lang} />
    </div>
    <dl className="wtour">
      {['match', 'profile', 'history'].map((k) => <div key={k}><dt>{t(`nav.${k}`)}</dt><dd>{t(`wel.tour.${k}`)}</dd></div>)}
      <div><dt>{t('set.sec.overlay')}</dt><dd>{t('wel.tour.overlay')}</dd></div>
      <div><dt>{t('wel.tour.trayTitle')}</dt><dd>{t('wel.tour.tray')}</dd></div>
    </dl>
  </>
}

export default function Welcome({ step, lang, connected, port }) {
  const player = useChosenPlayer()
  const main = useRef(null)
  const i = STEPS.indexOf(step)
  const last = i === STEPS.length - 1
  const next = () => (last ? closeWelcome() : goToStep(STEPS[i + 1]))
  // Al cambiar de paso, arriba del todo y con el foco en su título.
  useEffect(() => {
    window.scrollTo(0, 0)
    main.current.querySelector('h2').focus({ preventScroll: true })
  }, [step])
  const pending = (step === 'game' && !connected) || (step === 'player' && !player)

  return (
    <main ref={main} className={`welcome ${step}`}>
      {step === 'lang' && <Lang onNext={next} />}
      {step === 'game' && <Game connected={connected} port={port} />}
      {step === 'player' && <Player />}
      {step === 'tour' && <Tour lang={lang} />}
      {i > 0 && (
        <footer className="wfoot">
          <button type="button" className="btn" onClick={() => goToStep(STEPS[i - 1])}>{t('wel.back')}</button>
          <span className="muted">{t('wel.step', { n: i, total: STEPS.length - 1 })}</span>
          {last && <a className="btn" href="?demo" onClick={closeWelcome}>{t('wait.demo')}</a>}
          <button type="button" className={pending ? 'btn next' : 'btn next primary'} onClick={next}>{t(last ? 'wel.start' : pending ? 'wel.later' : 'wel.next')}</button>
        </footer>
      )}
    </main>
  )
}
