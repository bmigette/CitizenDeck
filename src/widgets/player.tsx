import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Bar, Empty, FieldBar, Stat } from '../components/ui'
import { fmtDuration, fmtNumber, useField } from '../format'
import { useStore } from '../store'

function useNow(ms = 1000) {
  const [now, setNow] = useState(Date.now())
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), ms)
    return () => clearInterval(id)
  }, [ms])
  return now
}

export function VitalsWidget() {
  const hr = useField('heart_rate')
  const hasActor = useStore((s) => s.hasActor)
  const { t } = useTranslation()
  if (!hasActor) return <Empty text={t('status.noPlayer')} />
  const bpm = hr.reading?.n ?? 70
  return (
    <div className="w-vitals">
      <div className="bars">
        <FieldBar id="health" tone="ok" />
        <FieldBar id="oxygen" tone="accent" />
        <FieldBar id="hunger" tone="amber" />
        <FieldBar id="thirst" tone="accent" />
      </div>
      <div className="stat-grid two">
        <div className={`stat heart ${hr.level ? `lvl-${hr.level}` : ''}`}>
          <div className="stat-label">{hr.label}</div>
          <div className="stat-value">
            <span className="heart-icon" style={{ animationDuration: `${60 / Math.max(30, bpm)}s` }}>
              ♥
            </span>
            {hr.value}
            <span className="unit">{hr.missing ? '' : hr.unit}</span>
          </div>
        </div>
        <Stat id="body_temp" />
      </div>
    </div>
  )
}

export function WalletWidget() {
  const { t, i18n } = useTranslation()
  const uec = useField('uec')
  const session = useStore((s) => s.session)
  const now = useNow(5000)
  const balance = uec.reading?.n
  const delta = balance !== undefined && session ? balance - session.start_uec : undefined
  const hours = session ? (now / 1000 - session.start_unix) / 3600 : 0
  const perHour = delta !== undefined && hours > 1 / 12 ? delta / hours : undefined
  const sign = (v: number) => (v > 0 ? '+' : v < 0 ? '−' : '±')
  return (
    <div className="w-wallet">
      <div className="wallet-balance">
        {balance === undefined ? '—' : fmtNumber(balance, i18n.language)}
        <span className="unit">aUEC</span>
      </div>
      {delta !== undefined && (
        <div className={`wallet-delta ${delta > 0 ? 'pos' : delta < 0 ? 'neg' : ''}`}>
          <span className="stat-label">{t('w.session')}</span>
          <span>
            {sign(delta)}
            {fmtNumber(Math.abs(delta), i18n.language)}
          </span>
          {perHour !== undefined && (
            <span className="muted">
              {t('w.perHour', { value: `${sign(perHour)}${fmtNumber(Math.abs(perHour), i18n.language)}` })}
            </span>
          )}
        </div>
      )}
    </div>
  )
}

export function ContractWidget() {
  const { t } = useTranslation()
  const contract = useStore((s) => s.contract)
  const now = useNow()
  if (!contract) return <Empty text={t('w.noContract')} hint={t('w.noContractHint')} />
  const left = contract.ends_at_unix_ms ? (contract.ends_at_unix_ms - now) / 1000 : null
  return (
    <div className="w-contract">
      <div className="contract-title">{contract.title}</div>
      {contract.giver && <div className="muted">{t('w.giver', { name: contract.giver })}</div>}
      {contract.objective && (
        <div className="contract-objective">
          <span className="objective-mark">◆</span>
          {contract.objective}
        </div>
      )}
      <Bar
        ratio={contract.total ? contract.completed / contract.total : 0}
        label={t('w.objectives', { done: contract.completed, total: contract.total })}
        tone="accent"
      />
      {left !== null && (
        <div className={`contract-timer ${left < 600 ? 'lvl-warning' : ''}`}>{t('w.endsIn', { time: fmtDuration(left) })}</div>
      )}
    </div>
  )
}

export function LocationWidget() {
  const { t } = useTranslation()
  const location = useStore((s) => s.location)
  const crime = useField('crime_stat')
  const player = useField('player_name')
  if (!location || location.hierarchy.length === 0) return <Empty text={t('w.unknownLocation')} />
  const places = location.hierarchy
  return (
    <div className="w-location">
      <div className="location-here">{places.at(-1)?.name}</div>
      <div className="breadcrumb">
        {places.slice(0, -1).map((p) => (
          <span key={p.id}>{p.name}</span>
        ))}
      </div>
      <div className="chips">
        <div className={`chip chip-${location.armistice ? 'ok' : 'caution'}`}>
          <span className="chip-value">{location.armistice ? t('w.armistice') : t('w.noArmistice')}</span>
        </div>
        {location.jurisdiction && (
          <div className="chip chip-idle">
            <span className="chip-label">{t('w.jurisdiction')}</span>
            <span className="chip-value">{location.jurisdiction.name}</span>
          </div>
        )}
        <div className={`chip chip-${(crime.reading?.n ?? 0) > 0 ? 'warning' : 'idle'}`}>
          <span className="chip-label">{t('w.crimeStat')}</span>
          <span className="chip-value">{crime.value}</span>
        </div>
      </div>
      {!player.missing && <div className="muted player">{player.value}</div>}
    </div>
  )
}

export function EnvironmentWidget() {
  const { t } = useTranslation()
  const breathable = useField('breathable')
  const hasActor = useStore((s) => s.hasActor)
  if (!hasActor) return <Empty text={t('status.noPlayer')} />
  return (
    <div className="w-env">
      <div className={`env-badge ${breathable.on ? 'ok' : 'warn'}`}>{breathable.on ? t('w.breathable') : t('w.helmet')}</div>
      <div className="stat-grid two">
        <Stat id="ext_temp" />
        <Stat id="ambient_radiation" />
        <Stat id="gravity" />
        <Stat id="pressure" />
      </div>
    </div>
  )
}
