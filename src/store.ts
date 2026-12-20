import { create } from 'zustand'
import type {
  Access,
  ContractInfo,
  FieldInfo,
  LayoutDoc,
  LocationInfo,
  QuantumInfo,
  Reading,
  StateView,
} from './types'

/** A game event detected by the backend and shared by every device. */
export interface FeedEvent {
  id: number
  at_ms: number
  kind: 'location' | 'quantum' | 'arrived' | 'contract' | 'objective' | 'died' | 'revived' | 'crime' | 'armistice_in' | 'armistice_out'
  text: string | null
}

interface Session {
  start_unix: number
  start_uec: number
}

interface ActionPulse {
  name: string
  status: string
  seq: number
}

interface Store {
  link: 'connecting' | 'online' | 'offline'
  access: Access | null
  state: StateView | null
  fieldDefs: Record<string, FieldInfo>
  readings: Record<string, Reading>
  location: LocationInfo | null
  quantum: QuantumInfo | null
  contract: ContractInfo | null
  gameState: string | null
  menuOpen: boolean
  hasActor: boolean
  hasVehicle: boolean
  session: Session | null
  layouts: LayoutDoc[]
  /** Newest first. */
  events: FeedEvent[]
  /** Last action triggered from any connected device. */
  lastAction: ActionPulse | null
  setLink: (link: Store['link']) => void
  setAccess: (access: Access) => void
  setState: (state: StateView) => void
  setLayouts: (layouts: LayoutDoc[]) => void
  receive: (msg: any) => void
}

export const useStore = create<Store>((set, get) => ({
  link: 'connecting',
  access: null,
  state: null,
  fieldDefs: {},
  readings: {},
  location: null,
  quantum: null,
  contract: null,
  gameState: null,
  menuOpen: false,
  hasActor: false,
  hasVehicle: false,
  session: null,
  layouts: [],
  events: [],
  lastAction: null,
  setLink: (link) => set({ link }),
  setAccess: (access) => set({ access }),
  setState: (state) => set({ state }),
  setLayouts: (layouts) => set({ layouts }),
  receive: (msg) => {
    switch (msg.t) {
      case 'hello': {
        const defs: Record<string, FieldInfo> = {}
        for (const f of msg.fields as FieldInfo[]) defs[f.id] = f
        set({
          link: 'online',
          access: msg.access,
          state: msg.state,
          layouts: msg.layouts,
          fieldDefs: defs,
          events: msg.events ?? [],
        })
        break
      }
      case 'state':
        set({ state: msg.state })
        break
      case 'layouts':
        set({ layouts: msg.layouts })
        break
      case 'event':
        set({ events: [msg.event, ...get().events].slice(0, 60) })
        break
      case 'action':
        set({
          lastAction: {
            name: String(msg.name ?? ''),
            status: String(msg.status ?? ''),
            seq: (get().lastAction?.seq ?? 0) + 1,
          },
        })
        break
      case 'frame': {
        const readings: Record<string, Reading> = msg.full ? {} : { ...get().readings }
        Object.assign(readings, msg.fields)
        for (const id of msg.removed as string[]) delete readings[id]
        set({
          readings,
          location: msg.location,
          quantum: msg.quantum,
          contract: msg.contract,
          gameState: msg.game_state,
          menuOpen: msg.menu_open,
          hasActor: msg.has_actor,
          hasVehicle: msg.has_vehicle,
          session: msg.session,
        })
        break
      }
    }
  },
}))
