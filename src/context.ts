import { useStore } from './store'
import type { GameContext, GridDoc, TabDoc, WidgetItem } from './types'
import { WIDGET_BY_TYPE } from './widgets/registry'

const COMBAT_MODES = new Set(['COMBAT', 'TURRET', 'MISSILE'])

/**
 * What the player is doing, from telemetry: the seat's operator mode (gunnery, mining,
 * salvage…), quantum travel, whether they sit in a vehicle, or are on foot.
 */
export function useGameContext(): GameContext {
  return useStore((s) => {
    if (!s.hasActor || s.menuOpen || (s.gameState && s.gameState !== 'IN_GAME')) return 'menu'
    const mode = s.readings.operator_mode?.e
    if (mode && COMBAT_MODES.has(mode)) return 'combat'
    if (mode === 'MINING') return 'mining'
    if (mode === 'SALVAGE') return 'salvage'
    const qt = s.quantum?.state
    if (qt === 'ALIGNING' || qt === 'TRAVELING' || mode === 'QUANTUM_NAVIGATION') return 'quantum'
    if (s.hasVehicle || s.readings.locomotion?.e === 'SEATED') return 'vehicle'
    return 'foot'
  })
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

export const newId = () => Math.random().toString(36).slice(2, 10)

/** A new widget placed below the others, sized for the grid. */
export function newItem(grid: GridDoc, type: string, deck: boolean): WidgetItem {
  const def = WIDGET_BY_TYPE[type]
  const [w, h] = deck ? (def.deckSize ?? [2, 2]) : def.size
  const bottom = grid.items.reduce((m, i) => Math.max(m, i.y + i.h), 0)
  return { i: newId(), type, x: 0, y: bottom, w: Math.min(w, grid.cols), h }
}
