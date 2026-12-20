import { useTranslation } from 'react-i18next'
import { api } from '../api'
import { useStore } from '../store'
import type { UpdateInfo } from '../types'

export function UpdateModal({
  currentVersion,
  update,
  onLater,
  onSkip,
}: {
  currentVersion: string
  update: UpdateInfo
  onLater: () => void
  onSkip: () => void
}) {
  const { t } = useTranslation()
  const access = useStore((s) => s.access)

  const openRelease = () => {
    if (access === 'local') {
      api('/api/update/open', { method: 'POST' }).catch(() => {
        window.open(update.url, '_blank', 'noopener,noreferrer')
      })
    } else {
      window.open(update.url, '_blank', 'noopener,noreferrer')
    }
    onLater()
  }

  return (
    <div className="modal-backdrop" onClick={onLater}>
      <div className="modal update-modal" role="dialog" aria-modal="true" aria-labelledby="update-title" onClick={(e) => e.stopPropagation()}>
        <h3 id="update-title">{t('update.title')}</h3>
        <div className="update-versions">
          <span className="muted">v{currentVersion}</span>
          <span className="update-arrow">→</span>
          <span className="update-latest">v{update.version}</span>
        </div>
        <p className="small">{t('update.intro', { name: update.name })}</p>
        {update.notes && <pre className="update-notes">{update.notes}</pre>}
        <div className="modal-actions update-actions">
          <button onClick={onSkip}>{t('update.skip')}</button>
          <div className="spacer" />
          <button onClick={onLater}>{t('update.later')}</button>
          <button className="primary" onClick={openRelease}>
            {t('update.download')}
          </button>
        </div>
      </div>
    </div>
  )
}
