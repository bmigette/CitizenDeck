import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { triggerAction } from '../api'
import { Empty, Ring, Stat } from '../components/ui'
import { levelClass, useField } from '../format'
import { useStore } from '../store'
import type { WidgetProps } from './registry'

export function EventsWidget() {
  const { t, i18n } = useTranslation()
  const events = useStore((s) => s.events)
  if (events.length === 0) return <Empty text={t('w.noEvents')} />
  const time = new Intl.DateTimeFormat(i18n.language, { hour: '2-digit', minute: '2-digit' })
  return (
    <ul className="w-events">
      {events.map((e) => (
        <li key={e.id} className={`ev ev-${e.kind}`}>
          <span className="ev-time">{time.format(e.at_ms)}</span>
          <span className="ev-text">{t(`events.${e.kind}`, { text: e.text ?? '' })}</span>
        </li>
      ))}
    </ul>
  )
}

export function PerformanceWidget() {
  const fps = useField('fps')
  const { t } = useTranslation()
  if (fps.missing) return <Empty text={t('app.noData')} hint="server.game.telemetry.debug.displayinfo = 1" />
  return (
    <div className="w-perf">
      <Stat id="fps" big />
      <div className="stat-grid three">
        <Stat id="frame_ms" />
        <Stat id="gpu_ms" />
        <Stat id="ping" />
        <Stat id="packet_loss" />
        <Stat id="server_fps" />
        <Stat id="vram" />
      </div>
    </div>
  )
}

/** Any catalog field, chosen in the widget settings. */
export function FieldWidget({ config }: WidgetProps) {
  const { t } = useTranslation()
  const id = String(config.field ?? '')
  const f = useField(id)
  if (!id) return <Empty text={t('w.pickField')} />
  return (
    <div className={`w-field ${levelClass(f.level)}`}>
      {f.ratio !== undefined ? (
        <Ring ratio={f.ratio} level={f.level}>
          <div className="ring-value">
            {f.value}
            <span className="unit">{f.missing ? '' : f.unit}</span>
          </div>
        </Ring>
      ) : (
        <div className="field-value">
          {f.value}
          <span className="unit">{f.missing ? '' : f.unit}</span>
        </div>
      )}
    </div>
  )
}

export function ClockWidget() {
  const { i18n } = useTranslation()
  const [now, setNow] = useState(new Date())
  useEffect(() => {
    const id = setInterval(() => setNow(new Date()), 1000)
    return () => clearInterval(id)
  }, [])
  const local = new Intl.DateTimeFormat(i18n.language, { hour: '2-digit', minute: '2-digit', second: '2-digit' })
  const utc = new Intl.DateTimeFormat(i18n.language, { hour: '2-digit', minute: '2-digit', timeZone: 'UTC' })
  return (
    <div className="w-clock">
      <div className="clock-main">{local.format(now)}</div>
      <div className="muted">UTC {utc.format(now)}</div>
    </div>
  )
}

/**
 * A Stream Deck–style key: one press sends one game action. Its light mirrors the matching
 * telemetry field, so you see the real state (gear down, doors open…).
 */
export function ButtonWidget({ config, editing }: WidgetProps) {
  const { t } = useTranslation()
  const action = String(config.action ?? '')
  const defs = useStore((s) => s.fieldDefs)
  const actionsAllowed = useStore((s) => s.state?.game.user_cfg.actions_enabled || s.state?.status.mode === 'demo')
  const stateField =
    (config.stateField as string | undefined) || Object.values(defs).find((d) => d.toggle === action)?.id || ''
  const f = useField(stateField)
  const [feedback, setFeedback] = useState<'ok' | 'err' | null>(null)
  const hold = Number(config.hold ?? 0) || undefined

  if (!action) return <Empty text={t('w.pickAction')} />
  const label = (config.label as string) || t(`action.${action}`, { defaultValue: action.replace(/^v_/, '').replaceAll('_', ' ') })
  const active = stateField ? (f.on ?? (f.reading?.e ? ['DEPLOYED', 'OPENED', 'LOCKED', 'DEPLOYING'].includes(f.reading.e) : undefined)) : undefined

  const press = async () => {
    if (editing) return
    try {
      const r = await triggerAction(action, hold)
      setFeedback(r.status === 'ok' ? 'ok' : 'err')
    } catch {
      setFeedback('err')
    }
    setTimeout(() => setFeedback(null), 700)
  }

  return (
    <button
      className={`deck-key ${active ? 'active' : ''} ${feedback ? `fb-${feedback}` : ''} ${editing ? 'editing' : ''}`}
      onClick={press}
      disabled={!editing && !actionsAllowed}
      title={actionsAllowed ? label : t('w.deckDisabled')}
      style={config.color ? ({ '--key-color': String(config.color) } as React.CSSProperties) : undefined}
    >
      <span className="key-led" />
      <span className="key-label">{label}</span>
      {stateField && !f.missing && <span className="key-state">{f.value}</span>}
      {feedback && <span className="key-feedback">{feedback === 'ok' ? t('w.pressed') : t('w.actionFailed')}</span>}
    </button>
  )
}
