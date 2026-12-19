import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { api, ApiError, pairCodeFromHash, setToken } from '../api'

function deviceName() {
  const ua = navigator.userAgent
  if (/iPad/.test(ua)) return 'iPad'
  if (/iPhone/.test(ua)) return 'iPhone'
  if (/Android/.test(ua)) return /Mobile/.test(ua) ? 'Android phone' : 'Android tablet'
  if (/Macintosh/.test(ua)) return 'Mac'
  if (/Windows/.test(ua)) return 'Windows PC'
  return 'Browser'
}

export function PairScreen({ onPaired }: { onPaired: () => void }) {
  const { t } = useTranslation()
  const [code, setCode] = useState(pairCodeFromHash() ?? '')
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  const claim = async (value: string) => {
    setBusy(true)
    setError(null)
    try {
      const r = await api<{ token: string }>('/api/pair/claim', { method: 'POST', json: { code: value, name: deviceName() } })
      setToken(r.token)
      history.replaceState(null, '', location.pathname)
      onPaired()
    } catch (e) {
      setError(e instanceof ApiError ? t(`pair.${e.message}`, { defaultValue: e.message }) : String(e))
    } finally {
      setBusy(false)
    }
  }

  useEffect(() => {
    const fromHash = pairCodeFromHash()
    if (fromHash) claim(fromHash)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  return (
    <div className="pair-screen">
      <div className="card">
        <img src="/logo.svg" alt="" width={72} height={72} />
        <h2>{t('pair.title')}</h2>
        <p className="muted">{t('pair.intro')}</p>
        <form
          onSubmit={(e) => {
            e.preventDefault()
            claim(code)
          }}
        >
          <input
            className="pair-input"
            inputMode="numeric"
            maxLength={6}
            placeholder="000000"
            value={code}
            onChange={(e) => setCode(e.target.value.replace(/\D/g, ''))}
            aria-label={t('pair.code')}
          />
          <button className="primary" disabled={busy || code.length !== 6}>
            {t('pair.submit')}
          </button>
        </form>
        {error && <p className="warn">{error}</p>}
      </div>
    </div>
  )
}
