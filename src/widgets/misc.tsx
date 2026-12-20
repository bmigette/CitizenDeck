import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useActionTrigger } from '../actions'
import { Empty, Ring, Stat } from '../components/ui'
import { fieldActiveState, levelClass, useField } from '../format'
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

/** Any catalog field, chosen in the widget settings. Toggles on click/tap when bound to an action. */
export function FieldWidget({ config, editing }: WidgetProps) {
  const { t } = useTranslation()
  const id = String(config.field ?? '')
  const f = useField(id)
  const action = f.def?.toggle ?? undefined
  const { actionsAllowed, feedback, pressed, trigger, pointerProps } = useActionTrigger(action, { editing })
  if (!id) return <Empty text={t('w.pickField')} />
  const content =
    f.ratio !== undefined ? (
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
    )
  if (action && !f.missing && !editing && actionsAllowed) {
    const active = fieldActiveState(f)
    return (
      <button
        type="button"
        className={`w-field w-field-action no-drag ${levelClass(f.level)} ${active ? 'active' : ''} ${pressed ? 'is-pressed' : ''} ${feedback ? `fb-${feedback}` : ''}`}
        onClick={trigger}
        aria-pressed={active}
        title={f.label}
        {...pointerProps}
      >
        {content}
      </button>
    )
  }
  return <div className={`w-field ${levelClass(f.level)}`}>{content}</div>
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
 * telemetry field, so you see the real state (gear down, doors open…) across every device.
 */
export function ButtonWidget({ config, editing }: WidgetProps) {
  const { t } = useTranslation()
  const action = String(config.action ?? '')
  const defs = useStore((s) => s.fieldDefs)
  const inferredField =
    action === 'v_master_mode_set_scm' || action === 'v_master_mode_set_stealth'
      ? 'master_mode'
      : Object.values(defs).find((d) => d.toggle === action)?.id || ''
  const stateField = (config.stateField as string | undefined) || inferredField
  const f = useField(stateField)
  const hold = Number(config.hold ?? 0) || undefined
  const { actionsAllowed, feedback, pressed, trigger, pointerProps } = useActionTrigger(action, { hold, editing })

  if (!action) return <Empty text={t('w.pickAction')} />
  const label = (config.label as string) || t(`action.${action}`, { defaultValue: action.replace(/^v_/, '').replaceAll('_', ' ') })
  let active: boolean | undefined
  if (stateField === 'master_mode' && action === 'v_master_mode_set_scm') {
    active = f.reading?.e === 'SCM'
  } else if (stateField === 'master_mode' && action === 'v_master_mode_set_stealth') {
    active = f.reading?.e === 'STEALTH'
  } else if (stateField) {
    active = fieldActiveState(f)
  }

  return (
    <button
      type="button"
      className={`deck-key ${!editing ? 'no-drag' : ''} ${active ? 'active' : ''} ${pressed ? 'is-pressed' : ''} ${feedback ? `fb-${feedback}` : ''} ${editing ? 'editing' : ''}`}
      onClick={trigger}
      disabled={!editing && !actionsAllowed}
      aria-pressed={active}
      title={actionsAllowed ? label : t('w.deckDisabled')}
      style={config.color ? ({ '--key-color': String(config.color) } as React.CSSProperties) : undefined}
      {...pointerProps}
    >
      <span className="key-led" />
      <span className="key-label">{label}</span>
      {stateField && !f.missing && <span className="key-state">{f.value}</span>}
      {feedback && <span className="key-feedback">{feedback === 'ok' ? t('w.pressed') : t('w.actionFailed')}</span>}
    </button>
  )
}
