import { useState } from 'react'
import type { TFunction } from 'i18next'
import { useTranslation } from 'react-i18next'
import { newId, newItem, tabFor, useGameContext } from '../context'
import { CONTEXTS, type GameContext, type LayoutDoc, type TabDoc } from '../types'
import { WIDGETS } from '../widgets/registry'
import { Dashboard } from './Dashboard'

export function AddWidget({ onAdd }: { onAdd: (type: string) => void }) {
  const { t } = useTranslation()
  return (
    <select className="add-widget" value="" onChange={(e) => e.target.value && onAdd(e.target.value)}>
      <option value="">＋ {t('edit.addWidget')}</option>
      {WIDGETS.map((w) => (
        <option key={w.type} value={w.type}>
          {t(`widgets.${w.type}`)}
        </option>
      ))}
    </select>
  )
}

function tabName(tab: TabDoc, t: TFunction) {
  return tab.name || (tab.context ? t(`context.${tab.context}`) : t('split.tab'))
}

/**
 * Context tabs on the left (on foot, flight, quantum, combat…), switched automatically by
 * what the player does; global information on the right.
 */
export function SplitView({
  layout,
  editing,
  onChange,
}: {
  layout: LayoutDoc
  editing: boolean
  onChange: (layout: LayoutDoc) => void
}) {
  const { t } = useTranslation()
  const context = useGameContext()
  const tabs = layout.tabs ?? []
  // A tab the player opened by hand: kept until the context changes.
  const [picked, setPicked] = useState<string | null>(null)
  const [seenContext, setSeenContext] = useState<GameContext>(context)
  if (context !== seenContext) {
    setSeenContext(context)
    if (!editing) setPicked(null)
  }

  const auto = tabFor(tabs, context)
  const activeId = (picked && tabs.some((x) => x.id === picked) ? picked : null) ?? auto ?? tabs[0]?.id
  const active = tabs.find((x) => x.id === activeId)

  const setTabs = (next: TabDoc[]) => onChange({ ...layout, tabs: next })
  const updateTab = (tab: TabDoc) => setTabs(tabs.map((x) => (x.id === tab.id ? tab : x)))

  const addTab = () => {
    const used = new Set(tabs.map((x) => x.context))
    const context = CONTEXTS.find((c) => !used.has(c)) ?? null
    const tab: TabDoc = { id: newId(), name: '', context, cols: 12, rowHeight: layout.rowHeight, items: [] }
    setTabs([...tabs, tab])
    setPicked(tab.id)
  }

  const removeTab = (tab: TabDoc) => {
    if (!confirm(t('split.deleteTabConfirm'))) return
    setTabs(tabs.filter((x) => x.id !== tab.id))
    setPicked(null)
  }

  const moveTab = (tab: TabDoc, by: number) => {
    const i = tabs.indexOf(tab)
    const j = i + by
    if (j < 0 || j >= tabs.length) return
    const next = [...tabs]
    ;[next[i], next[j]] = [next[j], next[i]]
    setTabs(next)
  }

  const split = Math.min(75, Math.max(30, layout.split ?? 58))

  return (
    <div className={`split ${editing ? 'is-editing' : ''}`} style={{ '--split': `${split}%` } as React.CSSProperties}>
      <section className="split-pane split-tabs">
        <nav className="tabbar" role="tablist">
          {tabs.map((tab) => (
            <button
              key={tab.id}
              role="tab"
              aria-selected={tab.id === activeId}
              className={`tab ${tab.id === activeId ? 'active' : ''} ${tab.id === auto ? 'live' : ''}`}
              onClick={() => setPicked(tab.id)}
              title={tab.id === auto ? t('split.followsGame') : undefined}
            >
              {tab.id === auto && <span className="tab-dot" />}
              {tabName(tab, t)}
            </button>
          ))}
          {editing && (
            <button className="tab tab-add" onClick={addTab}>
              ＋ {t('split.addTab')}
            </button>
          )}
          {!editing && picked && picked !== auto && auto && (
            <button className="tab tab-follow" onClick={() => setPicked(null)}>
              ↺ {t('split.followGame')}
            </button>
          )}
        </nav>

        {editing && active && (
          <div className="pane-tools">
            <input
              className="tab-name"
              value={active.name}
              placeholder={tabName({ ...active, name: '' }, t)}
              onChange={(e) => updateTab({ ...active, name: e.target.value })}
              aria-label={t('split.tabName')}
            />
            <label className="inline-field">
              <span>{t('split.showWhen')}</span>
              <select
                value={active.context ?? ''}
                onChange={(e) => updateTab({ ...active, context: (e.target.value || null) as GameContext | null })}
              >
                <option value="">{t('split.manual')}</option>
                {CONTEXTS.map((c) => (
                  <option key={c} value={c}>
                    {t(`context.${c}`)}
                  </option>
                ))}
              </select>
            </label>
            <button className="icon-btn" onClick={() => moveTab(active, -1)} title={t('split.moveLeft')}>
              ←
            </button>
            <button className="icon-btn" onClick={() => moveTab(active, 1)} title={t('split.moveRight')}>
              →
            </button>
            <button className="danger" onClick={() => removeTab(active)}>
              {t('split.deleteTab')}
            </button>
            <div className="spacer" />
            <AddWidget onAdd={(type) => updateTab({ ...active, items: [...active.items, newItem(active, type, false)] })} />
          </div>
        )}

        {active ? (
          <Dashboard key={active.id} layout={active} editing={editing} onChange={(items) => updateTab({ ...active, items })} />
        ) : (
          <div className="notice">{t('split.noTabs')}</div>
        )}
      </section>

      <section className="split-pane split-global">
        {editing && (
          <div className="pane-tools">
            <span className="pane-label">{t('split.global')}</span>
            <label className="inline-field">
              <span>{t('split.width')}</span>
              <input
                type="range"
                min={30}
                max={75}
                value={split}
                onChange={(e) => onChange({ ...layout, split: Number(e.target.value) })}
              />
            </label>
            <div className="spacer" />
            <AddWidget onAdd={(type) => onChange({ ...layout, items: [...layout.items, newItem(layout, type, false)] })} />
          </div>
        )}
        <Dashboard layout={layout} editing={editing} onChange={(items) => onChange({ ...layout, items })} />
      </section>
    </div>
  )
}
