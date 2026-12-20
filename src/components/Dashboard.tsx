import { useEffect, useMemo, useState } from 'react'
import ReactGridLayout, { useContainerWidth, type Layout, type LayoutItem } from 'react-grid-layout'
import 'react-grid-layout/css/styles.css'
import { useTranslation } from 'react-i18next'
import { api } from '../api'
import { fieldLabel } from '../format'
import { useStore } from '../store'
import type { ActionInfo, GridDoc, WidgetItem } from '../types'
import { WIDGET_BY_TYPE, type WidgetDef } from '../widgets/registry'
import { EditingContext } from '../actions'

const MARGIN = 10

function Panel({
  item,
  def,
  editing,
  compact,
  onConfigure,
  onRemove,
}: {
  item: WidgetItem
  def: WidgetDef
  editing: boolean
  /** Small tiles (deck): use the catalog's short labels, made for Stream Deck keys. */
  compact: boolean
  onConfigure: () => void
  onRemove: () => void
}) {
  const { t } = useTranslation()
  const defs = useStore((s) => s.fieldDefs)
  const config = item.config ?? {}
  let title = t(`widgets.${def.type}`)
  if (typeof config.title === 'string' && config.title) title = config.title
  else if (def.titleFrom && typeof config[def.titleFrom] === 'string' && config[def.titleFrom]) {
    const id = String(config[def.titleFrom])
    title = compact ? (defs[id]?.label ?? id) : fieldLabel(id, defs[id], t)
  }
  const Widget = def.component
  return (
    <div className={`panel ${def.bare ? 'panel-bare' : ''} ${editing ? 'panel-editing' : ''}`}>
      {!def.bare && (
        <div className="panel-head">
          <span className="panel-title">{title}</span>
        </div>
      )}
      <div className="panel-body">
        <EditingContext.Provider value={editing}>
          <Widget config={config} editing={editing} />
        </EditingContext.Provider>
      </div>
      {editing && (
        <div className="panel-actions no-drag">
          {def.options && (
            <button className="icon-btn" title={t('edit.configure')} onClick={onConfigure}>
              ⚙
            </button>
          )}
          <button className="icon-btn danger" title={t('edit.remove')} onClick={onRemove}>
            ✕
          </button>
        </div>
      )}
    </div>
  )
}

/** A grid of widgets: a whole dashboard or deck, or one side of a split layout. */
export function Dashboard({
  layout,
  deck = false,
  editing,
  onChange,
}: {
  layout: GridDoc
  deck?: boolean
  editing: boolean
  onChange: (items: WidgetItem[]) => void
}) {
  const { t } = useTranslation()
  const { width, containerRef, mounted } = useContainerWidth()
  const [configuring, setConfiguring] = useState<WidgetItem | null>(null)
  const isDeck = deck
  const stacked = !isDeck && width > 0 && width < 640 && layout.cols > 8

  const rowHeight = isDeck
    ? Math.max(64, Math.min(140, Math.floor((width - MARGIN * (layout.cols + 1)) / layout.cols)))
    : layout.rowHeight

  const items = useMemo(() => layout.items.filter((i) => WIDGET_BY_TYPE[i.type]), [layout.items])

  const gridLayout: LayoutItem[] = useMemo(() => {
    if (stacked) {
      // One column on phones: keep the reading order (top to bottom, left to right).
      let y = 0
      return [...items]
        .sort((a, b) => a.y - b.y || a.x - b.x)
        .map((i) => {
          const def = WIDGET_BY_TYPE[i.type]
          const h = Math.max(def.min?.[1] ?? 2, Math.round(i.h * 0.9))
          const out = { i: i.i, x: 0, y, w: 1, h, static: true }
          y += h
          return out
        })
    }
    return items.map((i) => {
      const def = WIDGET_BY_TYPE[i.type]
      const [minW, minH] = isDeck ? [1, 1] : (def.min ?? [2, 2])
      return { i: i.i, x: i.x, y: i.y, w: i.w, h: i.h, minW, minH }
    })
  }, [items, stacked, isDeck])

  const persist = (next: Layout) => {
    if (stacked) return
    const byId = new Map(next.map((l) => [l.i, l]))
    onChange(
      layout.items.map((i) => {
        const l = byId.get(i.i)
        return l ? { ...i, x: l.x, y: l.y, w: l.w, h: l.h } : i
      }),
    )
  }

  const remove = (id: string) => onChange(layout.items.filter((i) => i.i !== id))
  const saveConfig = (item: WidgetItem) => {
    onChange(layout.items.map((i) => (i.i === item.i ? item : i)))
    setConfiguring(null)
  }

  return (
    <div ref={containerRef} className={`dashboard ${isDeck ? 'is-deck' : ''} ${editing ? 'is-editing' : ''}`}>
      {stacked && editing && <div className="notice">{t('edit.stacked')}</div>}
      {items.length === 0 && <div className="notice">{t('edit.empty')}</div>}
      {mounted && width > 0 && (
        <ReactGridLayout
          layout={gridLayout}
          width={width}
          gridConfig={{ cols: stacked ? 1 : layout.cols, rowHeight: stacked ? 40 : rowHeight, margin: [MARGIN, MARGIN] }}
          dragConfig={{ enabled: editing && !stacked, cancel: '.no-drag', enableUserSelectHack: false }}
          resizeConfig={{ enabled: editing && !stacked, handles: ['se'] }}
          onDragStop={persist}
          onResizeStop={persist}
        >
          {items.map((item) => (
            <div key={item.i}>
              <Panel
                item={item}
                def={WIDGET_BY_TYPE[item.type]}
                editing={editing}
                onConfigure={() => setConfiguring(item)}
                onRemove={() => remove(item.i)}
                compact={isDeck || item.w * (width / layout.cols) < 200}
              />
            </div>
          ))}
        </ReactGridLayout>
      )}
      {configuring && <ConfigDialog item={configuring} onCancel={() => setConfiguring(null)} onSave={saveConfig} />}
    </div>
  )
}

function ConfigDialog({ item, onCancel, onSave }: { item: WidgetItem; onCancel: () => void; onSave: (i: WidgetItem) => void }) {
  const { t } = useTranslation()
  const def = WIDGET_BY_TYPE[item.type]
  const fieldDefs = useStore((s) => s.fieldDefs)
  const [config, setConfig] = useState<Record<string, unknown>>(item.config ?? {})
  const [actions, setActions] = useState<ActionInfo[]>([])

  useEffect(() => {
    if (def.options?.some((o) => o.type === 'action')) {
      api<ActionInfo[]>('/api/actions')
        .then(setActions)
        .catch(() => setActions([]))
    }
  }, [def])

  const fields = useMemo(
    () =>
      Object.values(fieldDefs)
        .map((d) => ({ id: d.id, label: fieldLabel(d.id, d, t) }))
        .sort((a, b) => a.label.localeCompare(b.label)),
    [fieldDefs, t],
  )
  // Actions the game allows, plus those the catalog knows (so a deck can be built offline).
  const actionNames = useMemo(() => {
    const names = new Set(actions.map((a) => a.name))
    for (const d of Object.values(fieldDefs)) if (d.toggle) names.add(d.toggle)
    return [...names]
      .map((n) => ({ name: n, label: t(`action.${n}`, { defaultValue: n }) }))
      .sort((a, b) => a.label.localeCompare(b.label))
  }, [actions, fieldDefs, t])

  const set = (key: string, value: unknown) => setConfig((c) => ({ ...c, [key]: value }))

  return (
    <div className="modal-backdrop" onClick={onCancel}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h3>
          {t('edit.configure')} · {t(`widgets.${def.type}`)}
        </h3>
        {def.options?.map((o) => (
          <label key={o.key} className={`form-row ${o.type === 'bool' ? 'inline' : ''}`}>
            <span>{t(o.label)}</span>
            {o.type === 'field' && (
              <select value={String(config[o.key] ?? '')} onChange={(e) => set(o.key, e.target.value)}>
                <option value="">{t('config.auto')}</option>
                {fields.map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.label}
                  </option>
                ))}
              </select>
            )}
            {o.type === 'action' && (
              <select value={String(config[o.key] ?? '')} onChange={(e) => set(o.key, e.target.value)}>
                <option value="">—</option>
                {actionNames.map((a) => (
                  <option key={a.name} value={a.name}>
                    {a.label}
                  </option>
                ))}
              </select>
            )}
            {o.type === 'text' && <input value={String(config[o.key] ?? '')} onChange={(e) => set(o.key, e.target.value)} />}
            {o.type === 'number' && (
              <input
                type="number"
                min={0}
                value={config[o.key] === undefined ? '' : String(config[o.key])}
                onChange={(e) => set(o.key, e.target.value === '' ? undefined : Number(e.target.value))}
              />
            )}
            {o.type === 'bool' && (
              <input type="checkbox" checked={config[o.key] !== false} onChange={(e) => set(o.key, e.target.checked)} />
            )}
            {o.type === 'color' && (
              <input type="color" value={String(config[o.key] ?? '#5fd7ff')} onChange={(e) => set(o.key, e.target.value)} />
            )}
          </label>
        ))}
        <div className="modal-actions">
          <button onClick={onCancel}>{t('app.cancel')}</button>
          <button className="primary" onClick={() => onSave({ ...item, config })}>
            {t('app.save')}
          </button>
        </div>
      </div>
    </div>
  )
}
