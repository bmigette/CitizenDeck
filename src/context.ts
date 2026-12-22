import { useStore } from './store'
import type {
  GameContext,
  GridDoc,
  LayoutDoc,
  LayoutRule,
  LayoutTrigger,
  LocationInfo,
  QuantumInfo,
  Reading,
  TabDoc,
  WidgetItem,
} from './types'
import { WIDGET_BY_TYPE } from './widgets/registry'

const COMBAT_MODES = new Set(['COMBAT', 'TURRET', 'MISSILE'])

export interface TelemetrySnap {
  hasActor: boolean
  hasVehicle: boolean
  menuOpen: boolean
  gameState: string | null
  readings: Record<string, Reading>
  quantum: QuantumInfo | null
  location: LocationInfo | null
}

/** Pure game context calculation from a telemetry snapshot. */
export function computeGameContext(s: TelemetrySnap): GameContext {
  if (!s.hasActor || s.menuOpen || (s.gameState && s.gameState !== 'IN_GAME')) return 'menu'
  const mode = s.readings.operator_mode?.e
  if (mode && COMBAT_MODES.has(mode)) return 'combat'
  if (mode === 'MINING') return 'mining'
  if (mode === 'SALVAGE') return 'salvage'
  const qt = s.quantum?.state
  if (qt === 'ALIGNING' || qt === 'TRAVELING' || mode === 'QUANTUM_NAVIGATION') return 'quantum'
  if (s.hasVehicle || s.readings.locomotion?.e === 'SEATED') return 'vehicle'
  return 'foot'
}

/**
 * What the player is doing, from telemetry: the seat's operator mode (gunnery, mining,
 * salvage…), quantum travel, whether they sit in a vehicle, or are on foot.
 */
export function useGameContext(): GameContext {
  return useStore((s) => computeGameContext(s))
}

/** Where to look when no tab is made for a context. */
const FALLBACK: Partial<Record<GameContext, GameContext>> = {
  quantum: 'vehicle',
  combat: 'vehicle',
  mining: 'vehicle',
  salvage: 'vehicle',
}

/** The tab to show in a context, or null to keep the current one. */
export function tabFor(tabs: TabDoc[], context: GameContext): string | null {
  let c: GameContext | undefined = context
  while (c) {
    const tab = tabs.find((t) => t.context === c)
    if (tab) return tab.id
    c = FALLBACK[c]
  }
  return null
}

export const LAYOUT_TRIGGERS: LayoutTrigger[] = [
  'ship',
  'context',
  'operator_mode',
  'master_mode',
  'locomotion',
  'vehicle_type',
  'crew_role',
  'landed',
  'armistice',
]

export const TRIGGER_VALUES: Partial<Record<LayoutTrigger, string[]>> = {
  context: ['foot', 'vehicle', 'quantum', 'combat', 'mining', 'salvage', 'menu'],
  operator_mode: ['FLIGHT', 'COMBAT', 'TURRET', 'MISSILE', 'MINING', 'SALVAGE', 'SCANNING', 'QUANTUM_NAVIGATION', 'REFUEL'],
  master_mode: ['SCM', 'NAVIGATION', 'STEALTH'],
  locomotion: ['ON_FOOT', 'EVA', 'SEATED'],
  vehicle_type: ['SPACESHIP', 'GROUND', 'GRAVLEV', 'BOAT'],
  crew_role: ['PILOT', 'GUNNER', 'CREW'],
  landed: ['landed', 'flying'],
  armistice: ['in', 'out'],
}

function readingText(r: Reading | undefined): string {
  const v = (r?.s ?? r?.x ?? '').trim()
  return v === '—' ? '' : v
}

function normalizeMatch(s: string): string {
  return s.toLowerCase().replace(/\s+/g, ' ').trim()
}

/** Whether a single auto-switch rule matches the current telemetry snapshot. */
export function ruleMatches(rule: LayoutRule, s: TelemetrySnap, context: GameContext): boolean {
  const want = normalizeMatch(rule.value)
  if (!want) return false
  const inGame = s.hasActor && !s.menuOpen && (!s.gameState || s.gameState === 'IN_GAME')

  switch (rule.trigger) {
    case 'ship': {
      if (!inGame || !s.hasVehicle) return false
      const parts = [
        readingText(s.readings.veh_manufacturer),
        readingText(s.readings.veh_name),
        readingText(s.readings.veh_class),
      ].filter(Boolean)
      if (parts.length === 0) return false
      const haystack = normalizeMatch(parts.join(' '))
      return haystack.includes(want)
    }
    case 'context':
      return context === want
    case 'operator_mode':
      return inGame && normalizeMatch(s.readings.operator_mode?.e ?? '') === want
    case 'master_mode':
      return inGame && s.hasVehicle && normalizeMatch(s.readings.master_mode?.e ?? '') === want
    case 'locomotion':
      return inGame && normalizeMatch(s.readings.locomotion?.e ?? '') === want
    case 'vehicle_type':
      return inGame && s.hasVehicle && normalizeMatch(s.readings.veh_type?.e ?? '') === want
    case 'crew_role':
      return inGame && s.hasVehicle && normalizeMatch(s.readings.crew_role?.e ?? '') === want
    case 'landed': {
      if (!inGame || !s.hasVehicle) return false
      const landed = s.readings.is_landed?.b
      if (landed === undefined) return false
      return want === 'landed' ? landed : want === 'flying' ? !landed : false
    }
    case 'armistice': {
      if (!inGame || !s.location) return false
      return want === 'in' ? s.location.armistice : want === 'out' ? !s.location.armistice : false
    }
    default:
      return false
  }
}

/** Returns the first matching enabled rule whose target layout exists, or null. */
export function matchLayoutRule(rules: LayoutRule[], layouts: LayoutDoc[], s: TelemetrySnap): LayoutRule | null {
  if (rules.length === 0) return null
  const validLayouts = new Set(layouts.map((l) => l.id))
  const context = computeGameContext(s)
  for (const rule of rules) {
    if (!rule.enabled || !validLayouts.has(rule.layout_id)) continue
    if (ruleMatches(rule, s, context)) return rule
  }
  return null
}

/** Live hook returning the active matched auto-switch rule for this device, or null. */
export function useMatchedLayoutRule(rules: LayoutRule[], layouts: LayoutDoc[], enabled: boolean): LayoutRule | null {
  return useStore((s) => {
    if (!enabled || rules.length === 0) return null
    return matchLayoutRule(rules, layouts, s)
  })
}

export const newId = () => Math.random().toString(36).slice(2, 10)

/** Deep-clones a layout with fresh IDs for the layout, every tab, and every widget item. */
export function cloneLayout(layout: LayoutDoc, name: string): LayoutDoc {
  const copy = structuredClone(layout)
  copy.id = newId()
  copy.name = name.trim()
  copy.items = copy.items.map((item) => ({ ...item, i: newId() }))
  if (copy.tabs) {
    copy.tabs = copy.tabs.map((tab) => ({
      ...tab,
      id: newId(),
      items: tab.items.map((item) => ({ ...item, i: newId() })),
    }))
  }
  return copy
}

/** A new widget placed below the others, sized for the grid. */
export function newItem(grid: GridDoc, type: string, deck: boolean): WidgetItem {
  const def = WIDGET_BY_TYPE[type]
  const [w, h] = deck ? (def.deckSize ?? [2, 2]) : def.size
  const bottom = grid.items.reduce((m, i) => Math.max(m, i.y + i.h), 0)
  return { i: newId(), type, x: 0, y: bottom, w: Math.min(w, grid.cols), h }
}
