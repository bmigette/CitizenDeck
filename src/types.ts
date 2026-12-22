// Shapes sent by the Rust backend (see src-tauri/src).

export interface Reading {
  /** Display text from CIG's field catalog (English, with unit). */
  x: string
  /** Number in display units. */
  n?: number
  /** Gauge maximum. */
  m?: number
  b?: boolean
  /** Enum member, or "NI" for a setting the ship doesn't have. */
  e?: string
  s?: string
  /** warning | danger | critical */
  l?: 'warning' | 'danger' | 'critical'
}

export interface FieldInfo {
  id: string
  label: string
  long_label: string | null
  unit: string | null
  kind: 'scalar' | 'ratio' | 'gauge' | 'enum' | 'bool' | 'count'
  precision: number | null
  textual: boolean
  states: string[]
  toggle: string | null
  invert: boolean
}

export interface Place {
  id: string
  name: string
}

export interface LocationInfo {
  hierarchy: Place[]
  jurisdiction: Place | null
  armistice: boolean
}

export interface QuantumInfo {
  state: string
  destination: Place | null
  eta_seconds: number | null
  remaining_m: number | null
  spool: number
  calibration: number
}

export interface ContractInfo {
  revision: number
  id: string
  title: string
  giver: string
  objective: string | null
  completed: number
  total: number
  ends_at_unix_ms: number | null
}

export interface Channel {
  name: string
  path: string
  log_age_secs: number | null
}

export interface UpdateInfo {
  version: string
  tag: string
  name: string
  url: string
  notes: string
  published_at: string | null
}

export type LayoutTrigger =
  | 'ship'
  | 'context'
  | 'operator_mode'
  | 'master_mode'
  | 'locomotion'
  | 'vehicle_type'
  | 'crew_role'
  | 'landed'
  | 'armistice'

export interface LayoutRule {
  id: string
  layout_id: string
  enabled: boolean
  trigger: LayoutTrigger
  value: string
}

export interface DevicePrefs {
  layout_id: string | null
  auto_switch: boolean
  rules: LayoutRule[]
}

export interface StateView {
  version: string
  status: {
    mode: 'live' | 'demo' | 'needs_setup'
    connection: 'connecting' | 'connected' | 'disconnected' | 'unauthenticated'
    last_error: string | null
    addr: string | null
  }
  game: {
    channels: Channel[]
    selected: Channel | null
    user_cfg: {
      exists: boolean
      telemetry_enabled: boolean
      passphrase_set: boolean
      actions_enabled: boolean
    }
    log_addr: string | null
    running: boolean
  }
  demo: boolean
  debug_log: boolean
  log_path: string
  manual_passphrase: boolean
  channel_override: string | null
  cargo_scu: number | null
  local_prefs: DevicePrefs
  remote: {
    enabled: boolean
    port: number
    url: string | null
    devices: { id: string; name: string; created_unix: number; last_seen_unix: number; prefs: DevicePrefs }[]
  }
  update: UpdateInfo | null
}

export interface WidgetItem {
  i: string
  type: string
  x: number
  y: number
  w: number
  h: number
  config?: Record<string, unknown>
}

/** What the player is doing, detected from telemetry. Tabs of a split layout follow it. */
export type GameContext = 'menu' | 'foot' | 'vehicle' | 'quantum' | 'combat' | 'mining' | 'salvage'

export const CONTEXTS: GameContext[] = ['foot', 'vehicle', 'quantum', 'combat', 'mining', 'salvage', 'menu']

/** One grid of widgets. */
export interface GridDoc {
  cols: number
  rowHeight: number
  items: WidgetItem[]
}

export interface TabDoc extends GridDoc {
  id: string
  /** Empty: the context name, translated. */
  name: string
  /** Shown automatically in this context; null for a tab you only open yourself. */
  context: GameContext | null
}

export interface LayoutDoc extends GridDoc {
  id: string
  /** Empty: a built-in name, translated. */
  name: string
  /** split: context tabs on the left, the layout's own items (global info) on the right. */
  kind: 'dashboard' | 'deck' | 'split'
  tabs?: TabDoc[]
  /** Width of the tabs side, in percent. */
  split?: number
}

export interface ActionInfo {
  name: string
  category: string
  holdable: boolean
}

export interface TradeSuggestion {
  commodity: string
  buy_terminal: string
  buy_price: number
  sell_terminal: string
  sell_location: string
  sell_body: string | null
  sell_system: string | null
  distance_gm: number | null
  sell_price: number
  margin: number
  scu: number | null
  profit: number | null
}

export interface TradeReport {
  location: string | null
  system: string | null
  body: string | null
  terminals: string[]
  buys: TradeSuggestion[]
  sells: { commodity: string; terminal: string; price: number; vs_best: number }[]
  cargo_scu: number | null
  ship: string | null
  updated_unix: number
  ready: boolean
}

export type Access = 'local' | 'device' | 'anonymous'
