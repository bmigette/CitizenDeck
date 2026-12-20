import { useEffect, useMemo, useRef, useState } from 'react'
import type { TFunction } from 'i18next'
import { useTranslation } from 'react-i18next'
import { api, connect, deleteLayout, pairCodeFromHash, saveLayout } from './api'
import { Dashboard } from './components/Dashboard'
import { PairScreen } from './components/PairScreen'
import { SettingsDrawer, SetupBanner } from './components/Settings'
import { AddWidget, SplitView } from './components/SplitView'
import { UpdateModal } from './components/UpdateModal'
import { newId, newItem } from './context'
import { useStore } from './store'
import type { LayoutDoc, TabDoc } from './types'

const LAYOUT_KEY = 'cd.layout'
const LEGACY_LAYOUT_KEY = 'scc.layout'
const SKIPPED_UPDATE_KEY = 'cd.skippedUpdate'
const LEGACY_SKIPPED_UPDATE_KEY = 'scc.skippedUpdate'

function readStored(key: string, legacyKey: string): string | null {
  const val = localStorage.getItem(key)
  if (val) return val
  const legacy = localStorage.getItem(legacyKey)
  if (legacy) {
    localStorage.setItem(key, legacy)
    localStorage.removeItem(legacyKey)
  }
  return legacy
}

function defaultLayoutId(layouts: LayoutDoc[]) {
  const w = window.innerWidth
  const wants = w < 700 ? ['deck'] : ['command', w < 1200 ? 'tablet' : 'cockpit']
  for (const want of wants) if (layouts.some((l) => l.id === want)) return want
  return layouts[0]?.id
}

/** The layout's name, or the translated name of a built-in layout. */
function layoutName(l: LayoutDoc, t: TFunction) {
  return l.name || t(`layoutNames.${l.id}`, { defaultValue: l.id })
}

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
  const state = useStore((s) => s.state)
  const layouts = useStore((s) => s.layouts)
  const setLayouts = useStore((s) => s.setLayouts)
  const [layoutId, setLayoutId] = useState<string | null>(
    new URLSearchParams(location.search).get('layout') ?? readStored(LAYOUT_KEY, LEGACY_LAYOUT_KEY),
  )
  const [editing, setEditing] = useState(new URLSearchParams(location.search).has('edit'))
  const [showSettings, setShowSettings] = useState(false)
  const [connection, setConnection] = useState(0)
  const [laterTag, setLaterTag] = useState<string | null>(null)
  const [skippedTag, setSkippedTag] = useState<string | null>(() => readStored(SKIPPED_UPDATE_KEY, LEGACY_SKIPPED_UPDATE_KEY))
  const [forceUpdateModal, setForceUpdateModal] = useState(false)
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
    update({ ...layout, items: [...layout.items, newItem(layout, type, layout.kind === 'deck')] })
  }

  const createLayout = (kind: LayoutDoc['kind']) => {
    const name = prompt(t('edit.name'), t(`edit.${kind}`))
    if (!name) return
    const tab = (context: TabDoc['context']): TabDoc => ({ id: newId(), name: '', context, cols: 12, rowHeight: 40, items: [] })
    const doc: LayoutDoc =
      kind === 'deck'
        ? { id: newId(), name, kind, cols: 4, rowHeight: 96, items: [] }
        : kind === 'split'
          ? { id: newId(), name, kind, cols: 12, rowHeight: 40, split: 58, items: [], tabs: [tab('foot'), tab('vehicle')] }
          : { id: newId(), name, kind, cols: 24, rowHeight: 40, items: [] }
    setLayouts([...layouts, doc])
    saveLayout(doc)
    selectLayout(doc.id)
    setEditing(true)
  }

  const renameLayout = () => {
    if (!layout) return
    const name = prompt(t('edit.name'), layoutName(layout, t))
    if (name) update({ ...layout, name })
  }

  const duplicateLayout = () => {
    if (!layout) return
    const doc: LayoutDoc = structuredClone({ ...layout, id: newId(), name: `${layoutName(layout, t)} 2` })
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
                {layoutName(l, t)}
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
          {layout.kind !== 'split' && <AddWidget onAdd={addWidget} />}
          <button onClick={() => createLayout('split')}>＋ {t('edit.split')}</button>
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
        {layout?.kind === 'split' && <SplitView key={layout.id} layout={layout} editing={editing} onChange={update} />}
        {layout && layout.kind !== 'split' && (
          <Dashboard
            key={layout.id}
            layout={layout}
            deck={layout.kind === 'deck'}
            editing={editing}
            onChange={(items) => update({ ...layout, items })}
          />
        )}
      </main>

      {showSettings && (
        <SettingsDrawer
          onClose={() => setShowSettings(false)}
          onShowUpdate={() => {
            setShowSettings(false)
            setForceUpdateModal(true)
          }}
        />
      )}

      {state?.update &&
        (forceUpdateModal || (access === 'local' && state.update.tag !== laterTag && state.update.tag !== skippedTag)) && (
          <UpdateModal
            currentVersion={state.version}
            update={state.update}
            onLater={() => {
              setLaterTag(state.update!.tag)
              setForceUpdateModal(false)
            }}
            onSkip={() => {
              localStorage.setItem(SKIPPED_UPDATE_KEY, state.update!.tag)
              setSkippedTag(state.update!.tag)
              setForceUpdateModal(false)
            }}
          />
        )}
    </div>
  )
}
