import { useState } from 'react'
import { DOWNLOAD_URL, NEWS_URL, dismissUpdate, installUpdate } from '../updates'
import { t } from '../i18n'

// Actualizar cierra la app: a mitad de partida se perdería lo que se lleva jugado.
export default function UpdateNotice({ version, playing }) {
  const [percent, setPercent] = useState(null) // null = sin empezar
  const [error, setError] = useState('')
  const install = async () => {
    setError('')
    setPercent(0)
    try {
      await installUpdate(setPercent)
    } catch (err) {
      setError(String(err))
      setPercent(null)
    }
  }
  if (percent != null) {
    return <div className="notice info update" role="status">{percent < 100 ? t('update.downloading', { n: percent }) : t('update.installing')}</div>
  }
  return (
    <div className="notice info update" role="status">
      {error
        ? <span>{t('update.error', { msg: error })} <a href={DOWNLOAD_URL} target="_blank" rel="noreferrer">{t('update.download')}</a></span>
        : <span>{t('update.new', { v: version })} <a href={NEWS_URL} target="_blank" rel="noreferrer">{t('update.news')}</a></span>}
      <button type="button" className="btn" disabled={playing} onClick={install}>{t(playing ? 'update.wait' : 'update.do')}</button>
      <button type="button" className="btn" onClick={dismissUpdate}>{t('update.later')}</button>
    </div>
  )
}
