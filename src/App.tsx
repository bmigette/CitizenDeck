import { useEffect, useMemo, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { api, connect, deleteLayout, pairCodeFromHash, saveLayout } from './api'
import { Dashboard } from './components/Dashboard'
import { PairScreen } from './components/PairScreen'
import { SettingsDrawer, SetupBanner } from './components/Settings'
import { useStore } from './store'
import type { LayoutDoc, WidgetItem } from './types'
import { WIDGETS } from './widgets/registry'

const LAYOUT_KEY = 'scc.layout'

function defaultLayoutId(layouts: LayoutDoc[]) {
  const w = window.innerWidth
  const want = w < 700 ? 'deck' : w < 1200 ? 'tablet' : 'cockpit'
  return layouts.find((l) => l.id === want)?.id ?? layouts[0]?.id
}

const newId = () => Math.random().toString(36).slice(2, 10)

function StatusPill() {
  const { t } = useTranslation()
  const link = useStore((s) => s.link)
  const state = useStore((s) => s.state)
  const gameState = useStore((s) => s.gameState)
  const menuOpen = useStore((s) => s.menuOpen)
  let key = 'connecting'
  let tone = 'idle'
  if (link !== 'online') {
    key = link === 'offline' ? 'offline' : 'connecting'
    tone = 'warn'
  } else if (state) {
    const { mode, connection } = state.status
    if (mode === 'demo') {
      key = 'demo'
      tone = 'demo'
    } else if (mode === 'needs_setup') {
      key = 'needs_setup'
      tone = 'warn'
    } else if (connection === 'connected') {
      key = menuOpen ? 'inMenu' : gameState && gameState !== 'IN_GAME' ? 'inMenu' : 'connected'
      tone = 'ok'
    } else if (connection === 'unauthenticated') {
      key = 'unauthenticated'
      tone = 'bad'
    } else {
      key = 'waiting'
    }
  }
  return (
    <span className={`pill pill-${tone}`}>
      <span className="pill-dot" />
      {t(`status.${key}`)}
    </span>
  )
}

export default function App() {
  const { t } = useTranslation()
  const access = useStore((s) => s.access)
  const layouts = useStore((s) => s.layouts)
  const setLayouts = useStore((s) => s.setLayouts)
  const [layoutId, setLayoutId] = useState<string | null>(
    new URLSearchParams(location.search).get('layout') ?? localStorage.getItem(LAYOUT_KEY),
  )
  const [editing, setEditing] = useState(new URLSearchParams(location.search).has('edit'))
  const [showSettings, setShowSettings] = useState(false)
  const [connection, setConnection] = useState(0)
  const saveTimer = useRef<number | undefined>(undefined)

  useEffect(() => connect(), [connection])

  const layout = useMemo(
    () => layouts.find((l) => l.id === layoutId) ?? layouts.find((l) => l.id === defaultLayoutId(layouts)),
    [layouts, layoutId],
  )

  const selectLayout = (id: string) => {
    setLayoutId(id)
    localStorage.setItem(LAYOUT_KEY, id)
  }

  /** Optimistic update, then save (debounced) so every device gets it. */
  const update = (next: LayoutDoc) => {
    setLayouts(layouts.map((l) => (l.id === next.id ? next : l)))
    window.clearTimeout(saveTimer.current)
    saveTimer.current = window.setTimeout(() => saveLayout(next).catch(console.error), 300)
  }

  const addWidget = (type: string) => {
    if (!layout) return
    const def = WIDGETS.find((w) => w.type === type)!
    const [w, h] = layout.kind === 'deck' ? (def.deckSize ?? [2, 2]) : def.size
    const bottom = layout.items.reduce((m, i) => Math.max(m, i.y + i.h), 0)
    const item: WidgetItem = { i: newId(), type, x: 0, y: bottom, w: Math.min(w, layout.cols), h }
    update({ ...layout, items: [...layout.items, item] })
  }

  const createLayout = (kind: LayoutDoc['kind']) => {
    const name = prompt(t('edit.name'), kind === 'deck' ? t('edit.deck') : t('edit.dashboard'))
    if (!name) return
    const doc: LayoutDoc =
      kind === 'deck'
        ? { id: newId(), name, kind, cols: 4, rowHeight: 96, items: [] }
        : { id: newId(), name, kind, cols: 24, rowHeight: 40, items: [] }
    setLayouts([...layouts, doc])
    saveLayout(doc)
    selectLayout(doc.id)
    setEditing(true)
  }

  const renameLayout = () => {
    if (!layout) return
    const name = prompt(t('edit.name'), layout.name)
    if (name) update({ ...layout, name })
  }

  const duplicateLayout = () => {
    if (!layout) return
    const doc = { ...layout, id: newId(), name: `${layout.name} 2`, items: layout.items.map((i) => ({ ...i })) }
    setLayouts([...layouts, doc])
    saveLayout(doc)
    selectLayout(doc.id)
  }

  const removeLayout = () => {
    if (!layout || !confirm(t('edit.deleteConfirm'))) return
    deleteLayout(layout.id)
    setLayoutId(null)
  }

  const resetLayouts = () => {
    if (confirm(t('edit.resetConfirm'))) api('/api/layouts/reset', { method: 'POST' })
  }

  if (access === 'anonymous' || (pairCodeFromHash() && access !== 'local')) {
    return <PairScreen onPaired={() => setConnection((c) => c + 1)} />
  }

  return (
    <div className="app">
      <header className="topbar">
        <div className="brand">
          <img src="/logo.svg" alt="" width={28} height={28} />
          <span className="brand-name">{t('app.name')}</span>
        </div>
        <StatusPill />
        <div className="spacer" />
        {layouts.length > 0 && (
          <select className="layout-select" value={layout?.id ?? ''} onChange={(e) => selectLayout(e.target.value)} aria-label={t('app.layout')}>
            {layouts.map((l) => (
              <option key={l.id} value={l.id}>
                {l.name}
              </option>
            ))}
          </select>
        )}
        <button className={`icon-btn ${editing ? 'active' : ''}`} onClick={() => setEditing((e) => !e)} title={t('app.edit')}>
          {editing ? '✓' : '✎'}
        </button>
        <button className="icon-btn" onClick={() => setShowSettings(true)} title={t('app.settings')}>
          ⚙
        </button>
      </header>

      {editing && layout && (
        <div className="edit-bar">
          <select value="" onChange={(e) => e.target.value && addWidget(e.target.value)}>
            <option value="">＋ {t('edit.addWidget')}</option>
            {WIDGETS.map((w) => (
              <option key={w.type} value={w.type}>
                {t(`widgets.${w.type}`)}
              </option>
            ))}
          </select>
          <button onClick={() => createLayout('dashboard')}>＋ {t('edit.dashboard')}</button>
          <button onClick={() => createLayout('deck')}>＋ {t('edit.deck')}</button>
          <button onClick={renameLayout}>{t('edit.rename')}</button>
          <button onClick={duplicateLayout}>{t('edit.duplicate')}</button>
          <button className="danger" onClick={removeLayout}>
            {t('edit.deleteLayout')}
          </button>
          <button onClick={resetLayouts}>{t('edit.reset')}</button>
          <div className="spacer" />
          <button className="primary" onClick={() => setEditing(false)}>
            {t('app.done')}
          </button>
        </div>
      )}

      <main>
        <SetupBanner />
        {layout && <Dashboard layout={layout} editing={editing} onChange={update} />}
      </main>

      {showSettings && <SettingsDrawer onClose={() => setShowSettings(false)} />}
    </div>
  )
}
