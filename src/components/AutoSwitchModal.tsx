import { useEffect, useMemo, useState } from 'react'
import type { TFunction } from 'i18next'
import { useTranslation } from 'react-i18next'
import { fetchShips } from '../api'
import { LAYOUT_TRIGGERS, TRIGGER_VALUES, newId, useGameContext } from '../context'
import { useStore } from '../store'
import type { DevicePrefs, LayoutDoc, LayoutRule, LayoutTrigger } from '../types'

function layoutName(l: LayoutDoc, t: TFunction) {
  return l.name || t(`layoutNames.${l.id}`, { defaultValue: l.id })
}

function triggerValueLabel(trigger: LayoutTrigger, value: string, t: TFunction): string {
  switch (trigger) {
    case 'context':
      return t(`context.${value}`, { defaultValue: value })
    case 'landed':
      return t(`autoSwitch.landedValues.${value}`, { defaultValue: value })
    case 'armistice':
      return t(`autoSwitch.armisticeValues.${value}`, { defaultValue: value })
    default:
      return t(`enum.${value}`, { defaultValue: value })
  }
}

export function AutoSwitchModal({
  prefs,
  layouts,
  currentLayoutId,
  onSave,
  onCloneCurrent,
  onClose,
}: {
  prefs: DevicePrefs
  layouts: LayoutDoc[]
  currentLayoutId: string | undefined
  onSave: (prefs: DevicePrefs) => void
  onCloneCurrent: () => LayoutDoc | null
  onClose: () => void
}) {
  const { t } = useTranslation()
  const [draft, setDraft] = useState<DevicePrefs>(() => structuredClone(prefs))
  const [ships, setShips] = useState<string[]>([])

  const hasVehicle = useStore((s) => s.hasVehicle)
  const readings = useStore((s) => s.readings)
  const context = useGameContext()

  const liveShip = useMemo(() => {
    if (!hasVehicle) return ''
    const raw = (readings.veh_name?.s ?? readings.veh_name?.x ?? '').trim()
    return raw && raw !== '—' ? raw : ''
  }, [hasVehicle, readings.veh_name])

  const liveOpMode = readings.operator_mode?.e
  const liveMasterMode = readings.master_mode?.e

  useEffect(() => {
    fetchShips()
      .then(setShips)
      .catch(() => setShips([]))
  }, [])

  const updateRule = (id: string, patch: Partial<LayoutRule>) => {
    setDraft((d) => ({
      ...d,
      rules: d.rules.map((r) => (r.id === id ? { ...r, ...patch } : r)),
    }))
  }

  const changeTrigger = (rule: LayoutRule, trigger: LayoutTrigger) => {
    const options = TRIGGER_VALUES[trigger]
    const value = trigger === 'ship' ? liveShip : (options?.[0] ?? '')
    updateRule(rule.id, { trigger, value })
  }

  const addRule = () => {
    const defaultTarget = currentLayoutId ?? layouts[0]?.id ?? ''
    if (!defaultTarget) return
    const trigger: LayoutTrigger = liveShip ? 'ship' : 'context'
    const value = liveShip || 'combat'
    const rule: LayoutRule = {
      id: newId(),
      layout_id: defaultTarget,
      enabled: true,
      trigger,
      value,
    }
    setDraft((d) => ({ ...d, rules: [...d.rules, rule] }))
  }

  const removeRule = (id: string) => {
    setDraft((d) => ({ ...d, rules: d.rules.filter((r) => r.id !== id) }))
  }

  const moveRule = (index: number, delta: number) => {
    const next = index + delta
    if (next < 0 || next >= draft.rules.length) return
    setDraft((d) => {
      const rules = [...d.rules]
      ;[rules[index], rules[next]] = [rules[next], rules[index]]
      return { ...d, rules }
    })
  }

  const liveSummary = [
    liveShip || null,
    t(`context.${context}`),
    liveOpMode ? t(`enum.${liveOpMode}`, { defaultValue: liveOpMode }) : null,
    hasVehicle && liveMasterMode ? t(`enum.${liveMasterMode}`, { defaultValue: liveMasterMode }) : null,
  ].filter(Boolean)

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal auto-modal" onClick={(e) => e.stopPropagation()}>
        <header className="auto-modal-head">
          <h3>{t('autoSwitch.title')}</h3>
          <button className="icon-btn" onClick={onClose} title={t('app.close')}>
            ✕
          </button>
        </header>

        <p className="muted small auto-note">{t('autoSwitch.sharedNote')}</p>

        <div className="form-row">
          <span>{t('autoSwitch.defaultLayout')}</span>
          <div className="input-group">
            <select
              value={draft.layout_id ?? ''}
              onChange={(e) => setDraft((d) => ({ ...d, layout_id: e.target.value || null }))}
            >
              <option value="">{t('autoSwitch.autoByScreen')}</option>
              {layouts.map((l) => (
                <option key={l.id} value={l.id}>
                  {layoutName(l, t)}
                </option>
              ))}
            </select>
            <button
              type="button"
              onClick={() => {
                const cloned = onCloneCurrent()
                if (cloned) setDraft((d) => ({ ...d, layout_id: cloned.id }))
              }}
            >
              ⧉ {t('edit.clone')}
            </button>
          </div>
        </div>

        <div className="auto-divider" />

        <label className="form-row inline">
          <input
            type="checkbox"
            checked={draft.auto_switch}
            onChange={(e) => setDraft((d) => ({ ...d, auto_switch: e.target.checked }))}
          />
          <span>{t('autoSwitch.enable')}</span>
        </label>

        {liveSummary.length > 0 && (
          <div className="auto-live small">
            <span className="muted">{t('autoSwitch.liveNow')}</span> {liveSummary.join(' · ')}
          </div>
        )}

        <p className="muted small auto-hint">{t('autoSwitch.priorityHint')}</p>

        <datalist id="cd-ship-suggestions">
          {ships.map((name) => (
            <option key={name} value={name} />
          ))}
        </datalist>

        <div className="rule-list">
          {draft.rules.length === 0 && <div className="notice">{t('autoSwitch.empty')}</div>}
          {draft.rules.map((rule, idx) => {
            const values = TRIGGER_VALUES[rule.trigger]
            return (
              <div key={rule.id} className={`rule-row ${rule.enabled ? '' : 'is-disabled'}`}>
                <input
                  type="checkbox"
                  checked={rule.enabled}
                  onChange={(e) => updateRule(rule.id, { enabled: e.target.checked })}
                  aria-label={t('autoSwitch.ruleEnabled')}
                />
                <select
                  value={rule.trigger}
                  onChange={(e) => changeTrigger(rule, e.target.value as LayoutTrigger)}
                  aria-label={t('autoSwitch.trigger')}
                >
                  {LAYOUT_TRIGGERS.map((tr) => (
                    <option key={tr} value={tr}>
                      {t(`autoSwitch.triggers.${tr}`)}
                    </option>
                  ))}
                </select>

                {rule.trigger === 'ship' ? (
                  <div className="rule-ship-input">
                    <input
                      list="cd-ship-suggestions"
                      value={rule.value}
                      placeholder={t('autoSwitch.shipPlaceholder')}
                      onChange={(e) => updateRule(rule.id, { value: e.target.value })}
                    />
                    {liveShip && (
                      <button
                        type="button"
                        className="icon-btn"
                        title={t('autoSwitch.useCurrentShip', { ship: liveShip })}
                        onClick={() => updateRule(rule.id, { value: liveShip })}
                      >
                        ⌖
                      </button>
                    )}
                  </div>
                ) : (
                  <select
                    value={rule.value}
                    onChange={(e) => updateRule(rule.id, { value: e.target.value })}
                    aria-label={t('autoSwitch.value')}
                  >
                    {(values ?? []).map((v) => (
                      <option key={v} value={v}>
                        {triggerValueLabel(rule.trigger, v, t)}
                      </option>
                    ))}
                  </select>
                )}

                <span className="rule-arrow">→</span>

                <select
                  value={rule.layout_id}
                  onChange={(e) => updateRule(rule.id, { layout_id: e.target.value })}
                  aria-label={t('autoSwitch.targetLayout')}
                >
                  {layouts.map((l) => (
                    <option key={l.id} value={l.id}>
                      {layoutName(l, t)}
                    </option>
                  ))}
                </select>

                <div className="rule-controls">
                  <button
                    type="button"
                    className="icon-btn"
                    disabled={idx === 0}
                    onClick={() => moveRule(idx, -1)}
                    title={t('autoSwitch.moveUp')}
                  >
                    ↑
                  </button>
                  <button
                    type="button"
                    className="icon-btn"
                    disabled={idx === draft.rules.length - 1}
                    onClick={() => moveRule(idx, 1)}
                    title={t('autoSwitch.moveDown')}
                  >
                    ↓
                  </button>
                  <button
                    type="button"
                    className="icon-btn danger"
                    onClick={() => removeRule(rule.id)}
                    title={t('app.delete')}
                  >
                    ✕
                  </button>
                </div>
              </div>
            )
          })}
        </div>

        <div className="row auto-add-row">
          <button type="button" onClick={addRule}>
            ＋ {t('autoSwitch.addRule')}
          </button>
        </div>

        <div className="modal-actions">
          <button type="button" onClick={onClose}>
            {t('app.cancel')}
          </button>
          <button type="button" className="primary" onClick={() => onSave(draft)}>
            {t('app.save')}
          </button>
        </div>
      </div>
    </div>
  )
}
