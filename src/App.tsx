import { useEffect, useMemo, useRef, useState } from 'react'
import type { TFunction } from 'i18next'
import { useTranslation } from 'react-i18next'
import { api, connect, deleteLayout, pairCodeFromHash, saveDevicePrefs, saveLayout } from './api'
import { AutoSwitchModal } from './components/AutoSwitchModal'
import { Dashboard } from './components/Dashboard'
import { PairScreen } from './components/PairScreen'
import { SettingsDrawer, SetupBanner } from './components/Settings'
import { AddWidget, SplitView } from './components/SplitView'
import { UpdateModal } from './components/UpdateModal'
import { cloneLayout, newId, newItem, useMatchedLayoutRule } from './context'
import { useStore } from './store'
import type { DevicePrefs, LayoutDoc, TabDoc } from './types'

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
  const devicePrefs = useStore((s) => s.devicePrefs)
  const devicePrefsLoaded = useStore((s) => s.devicePrefsLoaded)
  const setDevicePrefs = useStore((s) => s.setDevicePrefs)

  const queryLayout = useMemo(() => new URLSearchParams(location.search).get('layout'), [])
  const [fallbackLayoutId, setFallbackLayoutId] = useState<string | null>(() => readStored(LAYOUT_KEY, LEGACY_LAYOUT_KEY))
  // Temporary manual pick when an auto-switch rule is active; clears automatically when the matched rule changes.
  const [autoOverride, setAutoOverride] = useState<{ ruleId: string; layoutId: string } | null>(null)
  const [editing, setEditing] = useState(new URLSearchParams(location.search).has('edit'))
  const [editLayoutId, setEditLayoutId] = useState<string | null>(null)
  const [showSettings, setShowSettings] = useState(false)
  const [showAutoSwitch, setShowAutoSwitch] = useState(false)
  const [connection, setConnection] = useState(0)
  const [laterTag, setLaterTag] = useState<string | null>(null)
  const [skippedTag, setSkippedTag] = useState<string | null>(() => readStored(SKIPPED_UPDATE_KEY, LEGACY_SKIPPED_UPDATE_KEY))
  const [forceUpdateModal, setForceUpdateModal] = useState(false)
  const saveTimer = useRef<number | undefined>(undefined)

  useEffect(() => connect(), [connection])

  // Mirror the server-saved active layout for this device into localStorage for instant startup.
  useEffect(() => {
    if (!devicePrefsLoaded) return
    if (devicePrefs.layout_id) {
      localStorage.setItem(LAYOUT_KEY, devicePrefs.layout_id)
    }
  }, [devicePrefsLoaded, devicePrefs.layout_id])

  const matchedRule = useMatchedLayoutRule(
    devicePrefs.rules,
    layouts,
    devicePrefs.auto_switch && !editing && !queryLayout,
  )

  const baseLayoutId = queryLayout ?? devicePrefs.layout_id ?? fallbackLayoutId ?? defaultLayoutId(layouts)
  const activeOverride = matchedRule && autoOverride?.ruleId === matchedRule.id ? autoOverride.layoutId : null
  const isAutoSwitched = Boolean(matchedRule && !activeOverride && !editing && !queryLayout)
  const effectiveLayoutId =
    queryLayout ??
    (editing && editLayoutId ? editLayoutId : null) ??
    activeOverride ??
    matchedRule?.layout_id ??
    baseLayoutId

  const layout = useMemo(
    () => layouts.find((l) => l.id === effectiveLayoutId) ?? layouts.find((l) => l.id === defaultLayoutId(layouts)),
    [layouts, effectiveLayoutId],
  )

  const persistPrefs = (next: DevicePrefs) => {
    setDevicePrefs(next)
    if (next.layout_id) {
      setFallbackLayoutId(next.layout_id)
      localStorage.setItem(LAYOUT_KEY, next.layout_id)
    }
    saveDevicePrefs(next).catch(console.error)
  }

  const selectLayout = (id: string) => {
    if (editing) {
      setEditLayoutId(id)
    }
    if (matchedRule && !editing && !queryLayout) {
      // An auto-switch rule is active: temporarily override until the game event changes.
      if (id === matchedRule.layout_id) {
        setAutoOverride(null)
      } else {
        setAutoOverride({ ruleId: matchedRule.id, layoutId: id })
      }
      return
    }
    setAutoOverride(null)
    persistPrefs({ ...devicePrefs, layout_id: id })
  }

  const toggleEditing = () => {
    setEditing((prev) => {
      const next = !prev
      setEditLayoutId(next ? (layout?.id ?? null) : null)
      return next
    })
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
    persistPrefs({ ...devicePrefs, layout_id: doc.id })
    setEditLayoutId(doc.id)
    setEditing(true)
  }

  const renameLayout = () => {
    if (!layout) return
    const name = prompt(t('edit.name'), layoutName(layout, t))
    if (name) update({ ...layout, name })
  }

  const cloneCurrentLayout = (): LayoutDoc | null => {
    if (!layout) return null
    const suggested = t('edit.cloneDefaultName', { name: layoutName(layout, t) })
    const name = prompt(t('edit.clonePrompt'), suggested)
    if (!name?.trim()) return null
    const doc = cloneLayout(layout, name)
    setLayouts([...layouts, doc])
    saveLayout(doc).catch(console.error)
    if (editing) setEditLayoutId(doc.id)
    if (matchedRule && !editing) {
      setAutoOverride({ ruleId: matchedRule.id, layoutId: doc.id })
    } else {
      persistPrefs({ ...devicePrefs, layout_id: doc.id })
    }
    return doc
  }

  const removeLayout = () => {
    if (!layout || !confirm(t('edit.deleteConfirm'))) return
    const deletedId = layout.id
    deleteLayout(deletedId)
    setEditLayoutId(null)
    setAutoOverride(null)
    if (devicePrefs.layout_id === deletedId) {
      persistPrefs({ ...devicePrefs, layout_id: null })
      localStorage.removeItem(LAYOUT_KEY)
      setFallbackLayoutId(null)
    }
  }

  const resetLayouts = () => {
    if (confirm(t('edit.resetConfirm'))) api('/api/layouts/reset', { method: 'POST' })
  }

  const enabledRuleCount = devicePrefs.rules.filter((r) => r.enabled).length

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
          <div className="layout-picker">
            {isAutoSwitched && (
              <span className="auto-badge" title={t('autoSwitch.activeTooltip')}>
                ⚡
              </span>
            )}
            <select
              className="layout-select"
              value={layout?.id ?? ''}
              onChange={(e) => selectLayout(e.target.value)}
              aria-label={t('app.layout')}
            >
              {layouts.map((l) => (
                <option key={l.id} value={l.id}>
                  {layoutName(l, t)}
                </option>
              ))}
            </select>
            {activeOverride && (
              <button
                className="icon-btn"
                onClick={() => setAutoOverride(null)}
                title={t('autoSwitch.resumeAuto')}
              >
                ↺
              </button>
            )}
          </div>
        )}
        <button
          className={`icon-btn ${devicePrefs.auto_switch && enabledRuleCount > 0 ? 'auto-armed' : ''}`}
          onClick={() => setShowAutoSwitch(true)}
          title={t('autoSwitch.buttonTitle')}
        >
          ⚡
        </button>
        <button className={`icon-btn ${editing ? 'active' : ''}`} onClick={toggleEditing} title={t('app.edit')}>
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
          <button onClick={cloneCurrentLayout}>⧉ {t('edit.clone')}</button>
          <button className="danger" onClick={removeLayout}>
            {t('edit.deleteLayout')}
          </button>
          <button onClick={resetLayouts}>{t('edit.reset')}</button>
          <div className="spacer" />
          <button className="primary" onClick={toggleEditing}>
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

      {showAutoSwitch && (
        <AutoSwitchModal
          prefs={devicePrefs}
          layouts={layouts}
          currentLayoutId={layout?.id}
          onCloneCurrent={cloneCurrentLayout}
          onSave={(next) => {
            setAutoOverride(null)
            persistPrefs(next)
            setShowAutoSwitch(false)
          }}
          onClose={() => setShowAutoSwitch(false)}
        />
      )}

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
