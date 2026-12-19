import type { FC } from 'react'
import { ButtonWidget, ClockWidget, EventsWidget, FieldWidget, PerformanceWidget } from './misc'
import { ContractWidget, EnvironmentWidget, LocationWidget, VitalsWidget, WalletWidget } from './player'
import { QuantumWidget, TradeWidget } from './trip'
import {
  AnnunciatorWidget,
  FlightWidget,
  FuelWidget,
  IfcsWidget,
  LandingWidget,
  PowerWidget,
  ShieldsWidget,
  ShipWidget,
  WeaponsWidget,
} from './vehicle'

export interface WidgetProps {
  config: Record<string, unknown>
  editing: boolean
}

export interface OptionDef {
  key: string
  type: 'field' | 'action' | 'text' | 'number' | 'bool' | 'color'
  label: string
}

export interface WidgetDef {
  type: string
  component: FC<WidgetProps>
  /** Default size on a 24-column dashboard. */
  size: [number, number]
  min?: [number, number]
  /** Default size on a button deck. */
  deckSize?: [number, number]
  /** Draw without the panel title. */
  bare?: boolean
  options?: OptionDef[]
  /** Title from a config key instead of the widget name. */
  titleFrom?: string
}

export const WIDGETS: WidgetDef[] = [
  { type: 'ship', component: ShipWidget, size: [6, 5], min: [4, 4] },
  { type: 'shields', component: ShieldsWidget, size: [5, 7], min: [4, 5] },
  { type: 'power', component: PowerWidget, size: [5, 5], min: [3, 3] },
  { type: 'annunciators', component: AnnunciatorWidget, size: [6, 4], min: [4, 3] },
  { type: 'flight', component: FlightWidget, size: [6, 6], min: [4, 4] },
  { type: 'landing', component: LandingWidget, size: [5, 5], min: [4, 4] },
  { type: 'fuel', component: FuelWidget, size: [5, 4], min: [3, 3] },
  { type: 'quantum', component: QuantumWidget, size: [6, 5], min: [4, 4] },
  { type: 'vitals', component: VitalsWidget, size: [5, 6], min: [4, 4] },
  { type: 'wallet', component: WalletWidget, size: [5, 3], min: [3, 2] },
  { type: 'contract', component: ContractWidget, size: [7, 5], min: [4, 3] },
  { type: 'location', component: LocationWidget, size: [6, 4], min: [4, 3] },
  {
    type: 'trade',
    component: TradeWidget,
    size: [9, 8],
    min: [6, 5],
    options: [
      { key: 'rows', type: 'number', label: 'config.rows' },
      { key: 'showSells', type: 'bool', label: 'config.showSells' },
      { key: 'budget', type: 'bool', label: 'config.budget' },
    ],
  },
  { type: 'environment', component: EnvironmentWidget, size: [5, 4], min: [3, 3] },
  { type: 'weapons', component: WeaponsWidget, size: [6, 4], min: [4, 3] },
  { type: 'ifcs', component: IfcsWidget, size: [6, 5], min: [3, 3] },
  { type: 'events', component: EventsWidget, size: [6, 6], min: [3, 3] },
  { type: 'performance', component: PerformanceWidget, size: [5, 5], min: [3, 3] },
  {
    type: 'field',
    component: FieldWidget,
    size: [3, 3],
    min: [2, 2],
    deckSize: [1, 1],
    titleFrom: 'field',
    options: [
      { key: 'field', type: 'field', label: 'config.field' },
      { key: 'title', type: 'text', label: 'config.title' },
    ],
  },
  { type: 'clock', component: ClockWidget, size: [4, 3], min: [2, 2], deckSize: [2, 1] },
  {
    type: 'button',
    component: ButtonWidget,
    size: [3, 3],
    min: [2, 2],
    deckSize: [1, 1],
    bare: true,
    options: [
      { key: 'action', type: 'action', label: 'config.action' },
      { key: 'label', type: 'text', label: 'config.label' },
      { key: 'stateField', type: 'field', label: 'config.stateField' },
      { key: 'hold', type: 'number', label: 'config.hold' },
      { key: 'color', type: 'color', label: 'config.color' },
    ],
  },
]

export const WIDGET_BY_TYPE: Record<string, WidgetDef> = Object.fromEntries(WIDGETS.map((w) => [w.type, w]))
