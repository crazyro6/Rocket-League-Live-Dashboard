import { memo } from 'react'
import { t } from '../i18n'

// `lang` solo está para repintar al cambiar de idioma.
export default memo(function Feed({ eventFeed }) {
  return (
    <details className="feed" open>
      <summary>{t('feed.title')} <span>{eventFeed.length}</span></summary>
      <div className="feed-list">
        {eventFeed.map((e) => (
          <div key={e.id} className={`feed-item ${e.teamNum === 0 ? 'blue' : e.teamNum === 1 ? 'orange' : ''} ${e.mine ? 'mine' : ''}`}>
            <span className="feed-icon">{e.icon}</span>
            <span className="feed-text">{t(e.key, e.params)}</span>
            {e.detail && <span className="feed-detail">{e.detail}</span>}
          </div>
        ))}
      </div>
    </details>
  )
})
