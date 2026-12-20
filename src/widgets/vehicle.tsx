import { useTranslation } from 'react-i18next'
import { Bar, Empty, FieldBar, FieldChip, FieldLight, Light, Ring, Stat, type LightState } from '../components/ui'
import { fmtNumber, levelClass, useField } from '../format'
import { useStore } from '../store'

function useVehicle() {
  return useStore((s) => s.hasVehicle)
}

function NoVehicle() {
  const { t } = useTranslation()
  return <Empty text={t('w.noVehicle')} />
}

export function ShipWidget() {
  const { t } = useTranslation()
  const name = useField('veh_name')
  const maker = useField('veh_manufacturer')
  const landed = useField('is_landed')
  const mode = useField('master_mode')
  if (!useVehicle()) return <NoVehicle />
  const modeAction = mode.reading?.e === 'SCM' ? 'v_master_mode_set_stealth' : 'v_master_mode_set_scm'
  return (
    <div className="w-ship">
      <div className="ship-head">
        <div className="ship-maker">{maker.missing ? '' : maker.value}</div>
        <div className="ship-name">{name.value}</div>
      </div>
      <div className="chips">
        <FieldChip
          id="master_mode"
          action={modeAction}
          matchActions={['v_master_mode_set_scm', 'v_master_mode_set_stealth']}
        />
        <div className={`chip chip-${landed.on ? 'ok' : 'idle'}`}>
          <span className="chip-value">{landed.on ? t('w.landed') : t('w.flying')}</span>
        </div>
        <FieldChip id="gear" />
        <FieldChip id="lights" />
        <FieldChip id="doors_open" />
        <FieldChip id="doors_lock" />
      </div>
      <FieldBar id="hull" label={t('w.hull')} />
    </div>
  )
}

/** Top-down shield diagram: four arcs around the ship. */
export function ShieldsWidget() {
  const { t } = useTranslation()
  const level = useField('shields')
  const faces = {
    front: useField('shield_front'),
    back: useField('shield_back'),
    left: useField('shield_left'),
    right: useField('shield_right'),
  }
  if (!useVehicle()) return <NoVehicle />
  const arc = (ratio: number | undefined, rotate: number, cls: string) => (
    <path
      d="M 22 30 A 40 40 0 0 1 78 30"
      className={`shield-arc ${cls}`}
      style={{ opacity: 0.25 + 0.75 * (ratio ?? 0) }}
      transform={`rotate(${rotate} 50 55)`}
    />
  )
  return (
    <div className="w-shields">
      <div className="shield-diagram">
        <svg viewBox="0 0 100 110" preserveAspectRatio="xMidYMid meet">
          {arc(faces.front.ratio, 0, levelClass(faces.front.level))}
          {arc(faces.right.ratio, 90, levelClass(faces.right.level))}
          {arc(faces.back.ratio, 180, levelClass(faces.back.level))}
          {arc(faces.left.ratio, 270, levelClass(faces.left.level))}
          <path d="M50 32 L64 74 L50 66 L36 74 Z" className="ship-glyph" />
        </svg>
        <div className={`shield-level ${levelClass(level.level)}`}>
          {level.value}
          <span className="unit">{level.missing ? '' : level.unit}</span>
        </div>
      </div>
      <div className="shield-faces">
        <Stat id="shield_front" label={t('w.front')} />
        <Stat id="shield_back" label={t('w.back')} />
        <Stat id="shield_left" label={t('w.left')} />
        <Stat id="shield_right" label={t('w.right')} />
      </div>
      <FieldBar id="hull" label={t('w.hull')} />
    </div>
  )
}

const POWER = [
  'pwr_all',
  'pwr_plants',
  'pwr_engines',
  'pwr_weapons',
  'pwr_shields',
  'pwr_shield_emitters',
  'pwr_coolers',
  'pwr_life_support',
  'pwr_gravity_gen',
  'pwr_sensors',
]

export function PowerWidget() {
  if (!useVehicle()) return <NoVehicle />
  return (
    <div className="light-grid">
      {POWER.map((id) => (
        <FieldLight key={id} id={id} />
      ))}
    </div>
  )
}

const ANNUNCIATORS = ['ann_pwr', 'ann_wpn', 'ann_thr', 'ann_shld', 'ann_cool', 'ann_qdrv', 'ann_radr', 'ann_prox', 'ann_hit', 'ann_misl']

function Annunciator({ id }: { id: string }) {
  const { t } = useTranslation()
  const f = useField(id)
  const e = f.reading?.e
  let state: LightState = 'idle'
  if (e === 'NOMINAL') state = 'ok'
  else if (e === 'OFF') state = 'off'
  else if (e?.startsWith('MINOR')) state = 'caution'
  else if (e?.startsWith('MAJOR')) state = 'warning'
  return <Light state={state} label={t(`ann.${id}`)} flash={e?.endsWith('FLASHING')} title={`${f.label}: ${f.value}`} />
}

export function AnnunciatorWidget() {
  const anyWarning = useStore((s) => ANNUNCIATORS.some((id) => s.readings[id]?.e?.startsWith('MAJOR')))
  const anyCaution = useStore((s) => ANNUNCIATORS.some((id) => s.readings[id]?.e?.startsWith('MINOR')))
  if (!useVehicle()) return <NoVehicle />
  return (
    <div className={`w-ann ${anyWarning ? 'master-warning' : anyCaution ? 'master-caution' : ''}`}>
      <div className="annunciators">
        {ANNUNCIATORS.map((id) => (
          <Annunciator key={id} id={id} />
        ))}
      </div>
    </div>
  )
}

function Compass({ heading }: { heading: number | undefined }) {
  const h = heading ?? 0
  const marks = []
  for (let d = -90; d <= 90; d += 15) {
    const deg = (((Math.round(h / 15) * 15 + d) % 360) + 360) % 360
    const x = 50 + ((deg - h + 540) % 360 - 180) * (50 / 90)
    const label = deg % 90 === 0 ? ['N', 'E', 'S', 'W'][deg / 90] : deg % 45 === 0 ? String(deg) : ''
    marks.push(
      <g key={d} transform={`translate(${x} 0)`}>
        <line y1={label ? 4 : 8} y2={14} className="compass-tick" />
        {label && (
          <text y={24} className="compass-text" textAnchor="middle">
            {label}
          </text>
        )}
      </g>,
    )
  }
  return (
    <svg className="compass" viewBox="0 0 100 28" preserveAspectRatio="none">
      {marks}
      <path d="M50 0 L47 -0 L50 5 L53 0 Z" className="compass-pointer" />
      <line x1="50" x2="50" y1="0" y2="16" className="compass-center" />
    </svg>
  )
}

export function FlightWidget() {
  const heading = useField('heading')
  if (!useVehicle()) return <NoVehicle />
  return (
    <div className="w-flight">
      <Stat id="speed" big />
      <Compass heading={heading.reading?.n} />
      <div className="stat-grid">
        <Stat id="alt" />
        <Stat id="radar_alt" />
        <Stat id="vsi" />
        <Stat id="heading" />
        <Stat id="g_current" />
        <Stat id="g_max" />
      </div>
    </div>
  )
}

export function LandingWidget() {
  const { t } = useTranslation()
  const vsi = useField('vsi')
  const landed = useField('is_landed')
  if (!useVehicle()) return <NoVehicle />
  const v = vsi.reading?.n ?? 0
  return (
    <div className="w-landing">
      <Stat id="radar_alt" big />
      <div className={`vsi ${v < -8 ? 'lvl-danger' : v < -4 ? 'lvl-warning' : ''}`}>
        <span className="vsi-arrow" style={{ transform: `rotate(${v < 0 ? 180 : 0}deg)`, opacity: Math.abs(v) < 0.2 ? 0.2 : 1 }}>
          ▲
        </span>
        <span>{vsi.value}</span>
        <span className="unit">{vsi.missing ? '' : vsi.unit}</span>
      </div>
      <div className="chips">
        <div className={`chip chip-${landed.on ? 'ok' : 'idle'}`}>
          <span className="chip-value">{landed.on ? t('w.landed') : t('w.flying')}</span>
        </div>
        <FieldChip id="gear" />
        <FieldChip id="vtol" />
        <FieldChip id="ifcs_prox_assist_landing" />
      </div>
    </div>
  )
}

export function FuelWidget() {
  const engaged = useField('boost_engaged')
  if (!useVehicle()) return <NoVehicle />
  return (
    <div className="bars">
      <FieldBar id="h2_fuel" tone="accent" />
      <FieldBar id="qt_fuel" tone="amber" />
      <FieldBar id="boost_reserves" tone={engaged.on ? 'amber' : 'ok'} />
    </div>
  )
}

export function WeaponsWidget() {
  const { t, i18n } = useTranslation()
  const ready = useField('wpn_ready_count')
  const total = useField('wpn_total_count')
  const preset = useField('wpn_preset_name')
  const r = ready.reading?.n ?? 0
  const tot = total.reading?.n ?? 0
  if (total.missing && ready.missing) return <Empty text={t('w.noVehicle')} />
  return (
    <div className="w-weapons">
      <Ring ratio={tot ? r / tot : 0} level={tot && r < tot ? 'warning' : undefined}>
        <div className="ring-value">
          {fmtNumber(r, i18n.language)}/{fmtNumber(tot, i18n.language)}
        </div>
        <div className="ring-label">{t('w.ready')}</div>
      </Ring>
      <div className="w-weapons-side">
        <div className="stat">
          <div className="stat-label">{t('w.preset')}</div>
          <div className="stat-value small">{preset.value}</div>
        </div>
        <div className="stat-grid two">
          <Stat id="wpn_decoys" label={t('w.decoys')} />
          <Stat id="wpn_noise" label={t('w.noise')} />
        </div>
        <div className="chips">
          <FieldChip id="wpn_gimbal" />
          <FieldChip id="wpn_stagger" />
        </div>
      </div>
    </div>
  )
}

const IFCS = [
  'ifcs_coupled',
  'ifcs_esp',
  'ifcs_g_safe',
  'ifcs_speed_limiter',
  'ifcs_prox_assist',
  'ifcs_cruise',
  'ifcs_gravity_comp',
  'ifcs_stability',
  'ifcs_wind_comp',
  'ifcs_core',
]

export function IfcsWidget() {
  if (!useVehicle()) return <NoVehicle />
  return (
    <div className="chip-grid">
      {IFCS.map((id) => (
        <FieldChip key={id} id={id} />
      ))}
    </div>
  )
}

export { Bar }
