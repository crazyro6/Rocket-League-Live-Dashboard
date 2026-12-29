import { useState, useEffect, useRef } from 'react'
import { getVersion } from '@tauri-apps/api/app'
import { invoke } from '@tauri-apps/api/core'
import { enable, disable, isEnabled } from '@tauri-apps/plugin-autostart'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import { t, getLang, setLang } from '../i18n'
import { setSetting, pushPrefs } from '../settings'
import { DEMO } from '../demo'
import { exportBackup, importBackup, useSessions } from '../sessions'
import { KOFI_URL, REPO_URL, checkForUpdate } from '../updates'
import { addFavorites, forgetPlayer, useChosenPlayer, useFavorites } from '../profile'
import { PlayerForm } from './Profile'
import { getPrimeToken, setPrimeToken, testPrimeToken } from '../ranks'

const SECTIONS = ['general', 'profile', 'panel', 'performance', 'ranks', 'session', 'game', 'about']
const PRIME_URL = 'https://prime.rocketplanet.gg/access'

function Row({ label, help, children }) {
  return (
    <div className="set-row">
      <div><div className="set-label">{label}</div>{help && <p>{help}</p>}</div>
      <div className="set-control">{children}</div>
    </div>
  )
}

function Switch({ label, help, checked, onChange, disabled }) {
  return (
    <label className="set-row">
      <div><div className="set-label">{label}</div>{help && <p>{help}</p>}</div>
      <input type="checkbox" role="switch" className="switch" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
    </label>
  )
}

function Choice({ label, help, value, options, onChange }) {
  return (
    <Row label={label} help={help}>
      <div className="tabs" role="group" aria-label={label}>
        {options.map(([v, text]) => (
          <button key={v} type="button" className={v === value ? 'tab active' : 'tab'} aria-pressed={v === value} onClick={() => onChange(v)}>{text}</button>
        ))}
      </div>
    </Row>
  )
}

function Autostart() {
  const [on, setOn] = useState(null) // null = sin leer todavía
  useEffect(() => { isEnabled().then(setOn, () => {}) }, [])
  const toggle = async (next) => {
    try { await (next ? enable() : disable()) } catch (err) { console.warn('autostart:', err) }
    setOn(await isEnabled().catch(() => null))
  }
  return <Switch label={t('set.autostart')} help={t('set.autostart.help')} checked={!!on} disabled={on === null} onChange={toggle} />
}

function PrimeToken({ myPrimaryId }) {
  const [draft, setDraft] = useState(getPrimeToken)
  const [status, setStatus] = useState(null) // { kind, text }
  const save = async (token) => {
    setPrimeToken(token)
    pushPrefs()
    setDraft(token)
    if (!token) return setStatus({ kind: '', text: t('set.token.removed') })
    setStatus({ kind: '', text: t('set.token.checking') })
    try {
      const { expiresAt, account } = await testPrimeToken(token)
      if (account && account === myPrimaryId) return setStatus({ kind: 'neg', text: t('set.token.sameAccount') })
      const date = expiresAt ? new Date(expiresAt).toLocaleDateString(getLang(), { day: 'numeric', month: 'long', year: 'numeric' }) : '—'
      setStatus({ kind: 'pos', text: t('set.token.ok', { date }) })
    } catch (err) {
      setStatus({ kind: 'neg', text: t('set.token.bad', { msg: err.message }) })
    }
  }
  return (
    <form className="set-row stack" onSubmit={(e) => { e.preventDefault(); save(draft.trim()) }}>
      <div>
        <label className="set-label" htmlFor="prime-token">{t('set.token')}</label>
        <p>{t('set.token.help')} <a href={PRIME_URL} target="_blank" rel="noreferrer">prime.rocketplanet.gg/access</a></p>
      </div>
      <div className="set-field">
        <input id="prime-token" type="password" autoComplete="off" spellCheck={false} value={draft} onChange={(e) => setDraft(e.target.value)} />
        <button type="submit" className="btn">{t('set.token.save')}</button>
        {draft && <button type="button" className="btn" onClick={() => save('')}>{t('set.token.remove')}</button>}
      </div>
      <p role="status" className={status?.kind}>{status?.text}</p>
    </form>
  )
}

function Port({ value }) {
  const [draft, setDraft] = useState(String(value))
  const port = Number(draft)
  const valid = Number.isInteger(port) && port > 0 && port < 65536
  return (
    <Row label={t('set.port')} help={t('set.port.help')}>
      <input type="text" inputMode="numeric" className="set-port" aria-label={t('set.port')} aria-invalid={!valid} value={draft}
        onChange={(e) => setDraft(e.target.value)} onBlur={() => (valid ? setSetting('statsPort', port) : setDraft(String(value)))}
        onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
    </Row>
  )
}

function ProfilePlayer() {
  const chosen = useChosenPlayer()
  return <>
    <div className="set-row stack">
      <div><div className="set-label">{t('set.profile')}</div><p>{t('set.profile.help')}</p></div>
      <PlayerForm key={chosen?.primaryId} />
    </div>
    {chosen && <Row label={t('set.profile.auto')} help={t('set.profile.autoHelp')}><button type="button" className="btn" onClick={forgetPlayer}>{t('set.me.do')}</button></Row>}
  </>
}

// Si hay una versión nueva, el aviso con la descarga sale arriba (App.jsx).
function Updates() {
  const [status, setStatus] = useState(null) // { kind, text }
  const check = async () => {
    setStatus({ kind: '', text: t('set.update.checking') })
    try {
      const v = await checkForUpdate()
      setStatus({ kind: 'pos', text: v ? t('update.new', { v }) : t('set.update.latest') })
    } catch (err) {
      setStatus({ kind: 'neg', text: t('set.update.error', { msg: err.message }) })
    }
  }
  return (
    <div className="set-row stack">
      <div><div className="set-label">{t('set.update')}</div><p>{t('set.update.help')}</p></div>
      <div className="set-field"><button type="button" className="btn" onClick={check}>{t('set.update.check')}</button></div>
      <p role="status" className={status?.kind}>{status?.text}</p>
    </div>
  )
}

// El historial y los favoritos en un archivo, para cambiar de PC o formatear.
function Backup() {
  const { sessions, ready } = useSessions()
  const favorites = useFavorites()
  const [status, setStatus] = useState(null) // { kind, text }
  const input = useRef(null)
  const save = async () => {
    setStatus(null)
    try {
      // Con la hora, para no pisar una copia anterior.
      const name = `rl-match-pulse-${new Date().toLocaleString('sv').slice(0, 16).replace(' ', '-').replace(':', '.')}.json`
      const path = await invoke('backup_save', { name, text: exportBackup(favorites) })
      setStatus({ kind: 'pos', text: t('set.backup.saved', { path, n: sessions.length, f: favorites.length }) })
      revealItemInDir(path).catch(() => {})
    } catch (err) {
      setStatus({ kind: 'neg', text: t('set.backup.saveError', { msg: String(err) }) })
    }
  }
  const load = async (file) => {
    if (!file) return
    try {
      const backup = await importBackup(await file.text())
      const n = backup.added
      const f = addFavorites(backup.favorites)
      setStatus({ kind: 'pos', text: t(n || f ? 'set.backup.loaded' : 'set.backup.nothing', { n, f }) })
    } catch (err) {
      console.warn('import:', err)
      setStatus({ kind: 'neg', text: t('set.backup.loadError') })
    }
  }
  return (
    <div className="set-row stack">
      <div><div className="set-label">{t('set.backup')}</div><p>{t('set.backup.help')}</p></div>
      <div className="set-field">
        <button type="button" className="btn" disabled={!sessions.length && !favorites.length} onClick={save}>{t('set.backup.save')}</button>
        <button type="button" className="btn" disabled={!ready} onClick={() => input.current.click()}>{t('set.backup.load')}</button>
        <input ref={input} type="file" accept=".json" hidden onChange={(e) => { load(e.target.files[0]); e.target.value = '' }} />
      </div>
      <p role="status" className={status?.kind}>{status?.text}</p>
    </div>
  )
}

export default function Settings({ initialSection, settings, myPrimaryId, log, connLabel, onReset, onForgetMe, onClose }) {
  const [section, setSection] = useState(initialSection)
  const [version, setVersion] = useState('')
  const [forgotten, setForgotten] = useState(false)
  useEffect(() => { getVersion().then(setVersion, () => {}) }, [])
  useEffect(() => {
    const onKey = (e) => e.key === 'Escape' && onClose()
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose])
  const toggle = (key) => ({ label: t(`set.${key}`), help: t(`set.${key}.help`), checked: settings[key], onChange: (v) => setSetting(key, v) })

  return (
    <main className="settings" id="settings">
      <nav className="set-nav" aria-label={t('settings.open')}>
        {SECTIONS.map((s) => (
          <button key={s} type="button" className={s === section ? 'active' : ''} aria-current={s === section ? 'page' : undefined} onClick={() => setSection(s)}>{t(`set.sec.${s}`)}</button>
        ))}
      </nav>
      <section className="set-body" aria-labelledby="set-title">
        <div className="set-head">
          <h2 id="set-title">{t(`set.sec.${section}`)}</h2>
          <button type="button" className="btn" onClick={onClose}>{t('set.close')}</button>
        </div>

        {section === 'general' && <>
          <Choice label={t('lang.label')} value={getLang()} options={[['es', 'Español'], ['en', 'English']]} onChange={setLang} />
          <Autostart />
          <Switch {...toggle('closeToTray')} />
          <Switch {...toggle('alwaysOnTop')} />
        </>}

        {section === 'profile' && <ProfilePlayer />}

        {section === 'panel' && <>
          <Switch {...toggle('showBoost')} />
          <Switch {...toggle('showCareer')} />
          <Switch {...toggle('showFeed')} />
          <Switch {...toggle('showSession')} />
        </>}

        {section === 'performance' && <>
          <Choice label={t('set.refresh')} help={t('set.refresh.help')} value={settings.refresh} onChange={(v) => setSetting('refresh', v)}
            options={['smooth', 'balanced', 'saver'].map((v) => [v, t(`set.refresh.${v}`)])} />
          <p className="set-note">{t('set.performance.note')}</p>
        </>}

        {section === 'ranks' && <PrimeToken myPrimaryId={myPrimaryId} />}

        {section === 'session' && <>
          <Choice label={t('set.idleHours')} help={t('set.idleHours.help')} value={settings.idleHours} onChange={(v) => setSetting('idleHours', v)}
            options={[[1, '1 h'], [2, '2 h'], [6, '6 h'], [0, t('set.never')]]} />
          <Row label={t('set.reset')} help={t('set.reset.help')}>
            <button type="button" className="btn" onClick={() => { if (window.confirm(t('session.confirm'))) onReset() }}>{t('set.reset.do')}</button>
          </Row>
          {!DEMO && <Backup />}
          <Row label={t('set.me')} help={t('set.me.help')}>
            <button type="button" className="btn" disabled={forgotten} onClick={() => { onForgetMe(); setForgotten(true) }}>{t(forgotten ? 'set.me.done' : 'set.me.do')}</button>
          </Row>
        </>}

        {section === 'game' && <>
          <Row label={t('set.status')}><span>{connLabel}</span></Row>
          <Port key={settings.statsPort} value={settings.statsPort} />
          <div className="set-row stack">
            <div><div className="set-label">{t('set.enable')}</div><p>{t('set.enable.help')}</p></div>
            <pre>{'TAGame\\Config\\DefaultStatsAPI.ini\n\nPacketSendRate=30\nPort=' + settings.statsPort}</pre>
          </div>
          <div className="set-row stack"><div className="set-label">{t('wait.log')}</div><pre>{log.join('\n')}</pre></div>
        </>}

        {section === 'about' && <>
          <div className="set-about"><img src="/logo.svg" alt="" width="56" height="56" /><div><div className="set-label">RL Match Pulse</div><p>{version && t('set.version', { v: version })}</p></div></div>
          {!DEMO && <Updates />}
          <Row label={t('set.demo')} help={t('set.demo.help')}><a className="btn" href="?demo">{t('wait.demo')}</a></Row>
          <Row label={t('set.code')}><a className="btn" href={REPO_URL} target="_blank" rel="noreferrer">GitHub</a></Row>
          <Row label={t('set.kofi')} help={t('set.kofi.help')}><a className="kofi" href={KOFI_URL} target="_blank" rel="noreferrer"><img src="/kofi.png" alt="Ko-fi: Buy me a coffee" width="143" height="36" /></a></Row>
          <p className="set-note">{t('set.disclaimer')}</p>
        </>}
      </section>
    </main>
  )
}
