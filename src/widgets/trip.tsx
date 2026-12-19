import { useEffect, useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { api } from '../api'
import { Bar, Empty, FieldBar } from '../components/ui'
import { fmtAgo, fmtCompact, fmtDistance, fmtDuration, fmtNumber, useField } from '../format'
import { useStore } from '../store'
import type { TradeReport } from '../types'
import type { WidgetProps } from './registry'

export function QuantumWidget() {
  const { t, i18n } = useTranslation()
  const q = useStore((s) => s.quantum)
  const hasVehicle = useStore((s) => s.hasVehicle)
  if (!hasVehicle) return <Empty text={t('w.noVehicle')} />
  const state = q?.state ?? 'OFF'
  const active = state === 'ALIGNING' || state === 'TRAVELING'
  return (
    <div className={`w-quantum qt-${state.toLowerCase()}`}>
      <div className="qt-head">
        <span className="qt-state">{t(`enum.${state}`, { defaultValue: state })}</span>
      </div>
      {q?.destination ? (
        <>
          <div className="stat-label">{t('w.destination')}</div>
          <div className="qt-dest">{q.destination.name}</div>
        </>
      ) : (
        <div className="muted qt-none">{t('w.notTraveling')}</div>
      )}
      {state === 'TRAVELING' && (
        <div className="stat-grid two">
          <div className="stat stat-big">
            <div className="stat-label">{t('w.eta')}</div>
            <div className="stat-value">{q?.eta_seconds != null ? fmtDuration(q.eta_seconds) : '—'}</div>
          </div>
          <div className="stat">
            <div className="stat-label">{t('w.distance')}</div>
            <div className="stat-value">{q?.remaining_m != null ? fmtDistance(q.remaining_m, i18n.language) : '—'}</div>
          </div>
        </div>
      )}
      {state === 'ALIGNING' && (
        <div className="bars">
          <Bar ratio={q?.spool} label={t('w.spool')} value={`${fmtNumber((q?.spool ?? 0) * 100, i18n.language)}%`} tone="amber" />
          <Bar
            ratio={q?.calibration}
            label={t('w.calibration')}
            value={`${fmtNumber((q?.calibration ?? 0) * 100, i18n.language)}%`}
            tone="accent"
          />
        </div>
      )}
      {!active && <FieldBar id="qt_fuel" tone="amber" />}
    </div>
  )
}

/** Suggests trades from UEX prices when docked or landed, or for the quantum destination. */
export function TradeWidget({ config }: WidgetProps) {
  const { t, i18n } = useTranslation()
  const location = useStore((s) => s.location)
  const quantum = useStore((s) => s.quantum)
  const ship = useField('veh_name')
  const uec = useField('uec')
  const [report, setReport] = useState<TradeReport | null>(null)
  const [tick, setTick] = useState(0)
  const rows = Number(config.rows ?? 5)
  const showSells = config.showSells !== false
  const useBudget = config.budget !== false

  const heading = quantum && (quantum.state === 'ALIGNING' || quantum.state === 'TRAVELING') && quantum.destination
  const places = useMemo(() => {
    if (heading && quantum?.destination) {
      return [location?.hierarchy[0]?.name ?? '', quantum.destination.name].filter(Boolean)
    }
    return location?.hierarchy.map((p) => p.name) ?? []
  }, [heading, quantum?.destination, location])
  const key = places.join('|')
  const shipName = ship.reading?.s ?? ''
  // Round the budget so the wallet ticking doesn't refetch constantly.
  const budget = useBudget && uec.reading?.n !== undefined ? Math.floor(uec.reading.n / 10000) * 10000 : undefined

  useEffect(() => {
    const id = setInterval(() => setTick((x) => x + 1), 5 * 60 * 1000)
    return () => clearInterval(id)
  }, [])

  useEffect(() => {
    if (places.length < 2) {
      setReport(null)
      return
    }
    let cancelled = false
    const timer = setTimeout(async () => {
      const q = new URLSearchParams({ places: key })
      if (shipName) q.set('ship', shipName)
      if (budget) q.set('budget', String(budget))
      try {
        const r = await api<TradeReport>(`/api/trade?${q}`)
        if (!cancelled) setReport(r)
      } catch {
        /* keep the last report */
      }
    }, 600)
    return () => {
      cancelled = true
      clearTimeout(timer)
    }
  }, [key, shipName, budget, tick, places.length])

  const place = places.at(-1)
  if (!place || places.length < 2) return <Empty text={t('trade.noPlace')} />
  if (report && !report.ready) return <Empty text={t('trade.loading')} />
  if (report && !report.location) return <Empty text={t('trade.noMatch', { place })} />
  if (!report) return <Empty text={t('trade.loading')} />

  const money = (v: number) => fmtNumber(v, i18n.language)
  return (
    <div className="w-trade">
      <div className="trade-head">
        <span className="trade-place">
          {t(heading ? 'trade.heading' : 'trade.at', { place: report.location })}
          <span className="trade-where">{[report.body, report.system].filter(Boolean).join(' · ')}</span>
        </span>
        <span className="muted">
          {report.cargo_scu ? t('trade.cargo', { scu: fmtNumber(report.cargo_scu, i18n.language) }) : ''}
          {budget ? ` · ${t('trade.budget', { value: fmtCompact(budget, i18n.language) })}` : ''}
        </span>
      </div>
      <div className="trade-section">{t('trade.buyHere')}</div>
      {report.buys.length === 0 ? (
        <div className="muted">{t('trade.noTrade')}</div>
      ) : (
        <table className="trade-table">
          <tbody>
            {report.buys.slice(0, rows).map((b) => (
              <tr key={b.commodity}>
                <td className="commodity">{b.commodity}</td>
                <td className="route">
                  <span className="price">{money(b.buy_price)}</span>
                  <span className="arrow">→</span>
                  <span className="dest">
                    <span className="dest-name">{b.sell_location}</span>
                    <span className="dest-where">
                      {[b.sell_body !== b.sell_location ? b.sell_body : null, b.sell_system].filter(Boolean).join(' · ')}
                    </span>
                  </span>
                  <span className="price">{money(b.sell_price)}</span>
                </td>
                <td className="distance" title={t('trade.distance')}>
                  {b.distance_gm == null ? '—' : b.distance_gm < 1 ? '< 1 Gm' : `${fmtNumber(b.distance_gm, i18n.language)} Gm`}
                </td>
                <td className="margin">
                  +{money(b.margin)}
                  <span className="unit">{t('trade.perScu')}</span>
                </td>
                <td className="profit">{b.profit != null ? `+${fmtCompact(b.profit, i18n.language)}` : ''}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {showSells && report.sells.length > 0 && (
        <>
          <div className="trade-section">{t('trade.sellHere')}</div>
          <div className="sell-list">
            {report.sells.slice(0, Math.max(3, rows - 2)).map((s) => (
              <div key={s.commodity} className={`sell ${s.vs_best >= 0.99 ? 'best' : ''}`}>
                <span>{s.commodity}</span>
                <span className="price">{money(s.price)}</span>
                <span className="muted">
                  {t('trade.vsBest', { pct: `${fmtNumber(s.vs_best * 100, i18n.language)}%` })}
                </span>
              </div>
            ))}
          </div>
        </>
      )}
      <div className="trade-foot muted">{t('trade.updated', { when: fmtAgo(report.updated_unix, i18n.language) })}</div>
    </div>
  )
}
