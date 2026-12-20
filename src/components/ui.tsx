import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useActionTrigger } from '../actions'
import { fieldActiveState, levelClass, useField } from '../format'
import type { Reading } from '../types'

/** Label over a value, colored by the field's warning level. */
export function Stat({ id, label, big, className = '' }: { id: string; label?: string; big?: boolean; className?: string }) {
  const f = useField(id)
  return (
    <div className={`stat ${big ? 'stat-big' : ''} ${levelClass(f.level)} ${className}`}>
      <div className="stat-label">{label ?? f.label}</div>
      <div className="stat-value">
        {f.value}
        {f.unit && !f.missing && <span className="unit">{f.unit}</span>}
      </div>
    </div>
  )
}

export function Bar({
  ratio,
  label,
  value,
  level,
  tone,
}: {
  ratio: number | undefined
  label: ReactNode
  value?: ReactNode
  level?: Reading['l']
  tone?: 'accent' | 'amber' | 'ok'
}) {
  const pct = ratio === undefined ? 0 : Math.round(ratio * 1000) / 10
  return (
    <div className={`bar ${levelClass(level)} ${tone ? `tone-${tone}` : ''}`}>
      <div className="bar-head">
        <span className="bar-label">{label}</span>
        <span className="bar-value">{value}</span>
      </div>
      <div className="bar-track">
        <div className="bar-fill" style={{ width: `${pct}%` }} />
        <div className="bar-ticks" />
      </div>
    </div>
  )
}

/** A bar bound to a catalog field. */
export function FieldBar({ id, label, tone }: { id: string; label?: string; tone?: 'accent' | 'amber' | 'ok' }) {
  const f = useField(id)
  return (
    <Bar
      ratio={f.ratio}
      label={label ?? f.label}
      value={
        <>
          {f.value}
          {f.unit && !f.missing && <span className="unit">{f.unit}</span>}
        </>
      }
      level={f.level}
      tone={tone}
    />
  )
}

export function Ring({ ratio, children, level }: { ratio: number; children?: ReactNode; level?: Reading['l'] }) {
  const r = 42
  const c = 2 * Math.PI * r
  const arc = 0.75 // 270° gauge
  const filled = Math.max(0, Math.min(1, ratio)) * arc * c
  return (
    <div className={`ring ${levelClass(level)}`}>
      <svg viewBox="0 0 100 100" preserveAspectRatio="xMidYMid meet">
        <circle cx="50" cy="50" r={r} className="ring-track" strokeDasharray={`${arc * c} ${c}`} transform="rotate(135 50 50)" />
        <circle cx="50" cy="50" r={r} className="ring-fill" strokeDasharray={`${filled} ${c}`} transform="rotate(135 50 50)" />
      </svg>
      <div className="ring-center">{children}</div>
    </div>
  )
}

export type LightState = 'ok' | 'caution' | 'warning' | 'off' | 'idle'

export function Light({ state, label, flash, title }: { state: LightState; label: ReactNode; flash?: boolean; title?: string }) {
  return (
    <div className={`light light-${state} ${flash ? 'flash' : ''}`} title={title}>
      <span className="light-dot" />
      <span className="light-label">{label}</span>
    </div>
  )
}

/** A power/status light bound to a catalog field; becomes a clickable toggle when the field has an action. */
export function FieldLight({ id, label }: { id: string; label?: string }) {
  const { t } = useTranslation()
  const f = useField(id)
  const action = f.def?.toggle ?? undefined
  const { editing, actionsAllowed, feedback, pressed, trigger, pointerProps } = useActionTrigger(action)
  const state: LightState = f.missing ? 'idle' : f.on ? 'ok' : 'off'
  const text = label ?? f.label
  const interactive = Boolean(action && !f.missing && !editing && actionsAllowed)

  if (!interactive) {
    return <Light state={state} label={text} title={action && !actionsAllowed ? t('w.deckDisabled') : text} />
  }

  return (
    <button
      type="button"
      className={`light light-action light-${state} no-drag ${pressed ? 'is-pressed' : ''} ${feedback ? `fb-${feedback}` : ''}`}
      onClick={trigger}
      aria-pressed={f.on}
      title={text}
      {...pointerProps}
    >
      <span className="light-dot" />
      <span className="light-label">{text}</span>
    </button>
  )
}

/** An on/off/not-installed chip bound to a catalog field; clickable/tappable when it has a game action. */
export function FieldChip({
  id,
  label,
  action,
  matchActions,
}: {
  id: string
  label?: string
  action?: string
  matchActions?: string[]
}) {
  const { t } = useTranslation()
  const f = useField(id)
  const resolvedAction = action ?? f.def?.toggle ?? undefined
  const { editing, actionsAllowed, feedback, pressed, trigger, pointerProps } = useActionTrigger(resolvedAction, {
    matchActions,
  })
  const active = fieldActiveState(f)
  const state: LightState =
    f.missing || f.reading?.e === 'NI' ? 'idle' : active === undefined ? 'ok' : active ? 'ok' : 'off'
  const interactive = Boolean(resolvedAction && !f.missing && f.reading?.e !== 'NI' && !editing && actionsAllowed)

  if (!interactive) {
    return (
      <div className={`chip chip-${state}`} title={resolvedAction && !actionsAllowed ? t('w.deckDisabled') : f.label}>
        <span className="chip-label">{label ?? f.label}</span>
        <span className="chip-value">{f.value}</span>
      </div>
    )
  }

  return (
    <button
      type="button"
      className={`chip chip-action chip-${state} no-drag ${pressed ? 'is-pressed' : ''} ${feedback ? `fb-${feedback}` : ''}`}
      onClick={trigger}
      aria-pressed={active}
      title={f.label}
      {...pointerProps}
    >
      <span className="chip-label">{label ?? f.label}</span>
      <span className="chip-value">{f.value}</span>
    </button>
  )
}

export function Empty({ text, hint }: { text: string; hint?: string }) {
  return (
    <div className="empty">
      <div>{text}</div>
      {hint && <div className="empty-hint">{hint}</div>}
    </div>
  )
}
