import type { TFunction } from 'i18next'
import { useTranslation } from 'react-i18next'
import { useStore } from './store'
import type { FieldInfo, Reading } from './types'

export const NO_DATA = '—'

const numberFormats = new Map<string, Intl.NumberFormat>()
export function fmtNumber(value: number, lang: string, digits = 0, opts: Intl.NumberFormatOptions = {}) {
  const key = `${lang}|${digits}|${JSON.stringify(opts)}`
  let f = numberFormats.get(key)
  if (!f) {
    f = new Intl.NumberFormat(lang, { maximumFractionDigits: digits, minimumFractionDigits: digits, ...opts })
    numberFormats.set(key, f)
  }
  return f.format(value)
}

export function fmtCompact(value: number, lang: string) {
  return fmtNumber(value, lang, 1, { notation: 'compact', minimumFractionDigits: 0 })
}

export function fmtDuration(totalSeconds: number) {
  const s = Math.max(0, Math.ceil(totalSeconds))
  const h = Math.floor(s / 3600)
  const m = Math.floor((s % 3600) / 60)
  const sec = s % 60
  const pad = (n: number) => String(n).padStart(2, '0')
  return h > 0 ? `${h}:${pad(m)}:${pad(sec)}` : `${m}:${pad(sec)}`
}

export function fmtDistance(meters: number, lang: string) {
  if (meters >= 1e9) return `${fmtNumber(meters / 1e9, lang, 2)} Gm`
  if (meters >= 1e6) return `${fmtNumber(meters / 1e6, lang, 1)} Mm`
  if (meters >= 1e3) return `${fmtNumber(meters / 1e3, lang, 1)} km`
  return `${fmtNumber(meters, lang, 0)} m`
}

export function fmtAgo(unix: number, lang: string) {
  const rtf = new Intl.RelativeTimeFormat(lang, { numeric: 'auto' })
  const diff = unix - Date.now() / 1000
  const abs = Math.abs(diff)
  if (abs < 60) return rtf.format(Math.round(diff), 'second')
  if (abs < 3600) return rtf.format(Math.round(diff / 60), 'minute')
  if (abs < 86400) return rtf.format(Math.round(diff / 3600), 'hour')
  return rtf.format(Math.round(diff / 86400), 'day')
}

export interface Formatted {
  value: string
  unit: string
  level?: Reading['l']
  /** 0..1 for gauges, ratios and percentages. */
  ratio?: number
  on?: boolean
  missing: boolean
}

type T = TFunction

export function formatReading(r: Reading | undefined, def: FieldInfo | undefined, t: T, lang: string): Formatted {
  if (!r) return { value: NO_DATA, unit: '', missing: true }
  const unit = def?.unit ?? ''
  if (r.e !== undefined) {
    return { value: t(`enum.${r.e}`, { defaultValue: r.x }), unit: '', on: r.b, missing: false }
  }
  if (r.b !== undefined) {
    // An inverted toggle reads the opposite of its label (ifcs_coupled is labelled "Decoupled").
    const on = def?.invert ? !r.b : r.b
    return { value: t(on ? 'app.on' : 'app.off'), unit: '', on, missing: false }
  }
  if (r.s !== undefined) return { value: r.s || NO_DATA, unit: '', missing: !r.s }
  if (r.n === undefined || def?.textual) return { value: r.x || NO_DATA, unit: '', level: r.l, missing: r.n === undefined && !r.x }

  const digits = def?.precision ?? (def?.kind === 'count' ? 0 : 1)
  let ratio: number | undefined
  if (r.m !== undefined && r.m > 0) ratio = r.n / r.m
  else if (unit === '%') ratio = r.n / 100
  else if (def?.kind === 'ratio') ratio = r.n
  return {
    value: fmtNumber(r.n, lang, digits),
    unit,
    level: r.l,
    ratio: ratio === undefined ? undefined : Math.max(0, Math.min(1, ratio)),
    missing: false,
  }
}

/** A field's translated label: our translation, else the catalog's English label. */
export function fieldLabel(id: string, def: FieldInfo | undefined, t: T, short = false) {
  if (short && def) return t(`field.${id}`, { defaultValue: def.long_label ?? def.label })
  return t(`field.${id}`, { defaultValue: def?.long_label ?? def?.label ?? id })
}

export function useField(id: string) {
  const { t, i18n } = useTranslation()
  const r = useStore((s) => s.readings[id])
  const def = useStore((s) => s.fieldDefs[id])
  return { ...formatReading(r, def, t, i18n.language), label: fieldLabel(id, def, t), reading: r, def }
}

export function levelClass(level?: Reading['l']) {
  return level ? `lvl-${level}` : ''
}

const ACTIVE_ENUMS = new Set(['DEPLOYED', 'DEPLOYING', 'OPENED', 'LOCKED'])
const INACTIVE_ENUMS = new Set(['RETRACTED', 'RETRACTING', 'CLOSED', 'UNLOCKED', 'OFF'])

/** Resolves whether a boolean or toggleable enum field is currently in its active state. */
export function fieldActiveState(f: Pick<Formatted, 'on' | 'missing'> & { reading?: Reading }): boolean | undefined {
  if (f.missing || f.reading?.e === 'NI') return undefined
  if (f.on !== undefined) return f.on
  const e = f.reading?.e
  if (!e) return undefined
  if (ACTIVE_ENUMS.has(e)) return true
  if (INACTIVE_ENUMS.has(e)) return false
  return undefined
}
