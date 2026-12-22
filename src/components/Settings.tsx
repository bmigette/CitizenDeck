import QRCode from 'qrcode'
import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { api, saveRemoteDevicePrefs } from '../api'
import { fmtAgo } from '../format'
import { LANGUAGES } from '../i18n'
import { useStore } from '../store'
import type { StateView, UpdateInfo } from '../types'

const post = (path: string, json: unknown) => api<StateView>(path, { method: 'POST', json })

export function SettingsDrawer({ onClose, onShowUpdate }: { onClose: () => void; onShowUpdate: () => void }) {
  const { t, i18n } = useTranslation()
  const state = useStore((s) => s.state)
  const access = useStore((s) => s.access)
  const local = access === 'local'
  const [checkStatus, setCheckStatus] = useState<'idle' | 'checking' | 'upToDate' | 'failed'>('idle')

  const checkUpdates = async () => {
    setCheckStatus('checking')
    try {
      const r = await api<{ update: UpdateInfo | null }>('/api/update/check', { method: 'POST' })
      if (r.update) {
        setCheckStatus('idle')
        onShowUpdate()
      } else {
        setCheckStatus('upToDate')
      }
    } catch {
      setCheckStatus('failed')
    }
  }

  return (
    <div className="drawer-backdrop" onClick={onClose}>
      <aside className="drawer" onClick={(e) => e.stopPropagation()}>
        <header className="drawer-head">
          <h2>{t('settings.title')}</h2>
          <button className="icon-btn" onClick={onClose} title={t('app.close')}>
            ✕
          </button>
        </header>

        <section>
          <h3>{t('settings.language')}</h3>
          <div className="segmented">
            {LANGUAGES.map((l) => (
              <button
                key={l.code}
                className={i18n.resolvedLanguage === l.code ? 'active' : ''}
                onClick={() => i18n.changeLanguage(l.code)}
              >
                {l.label}
              </button>
            ))}
          </div>
        </section>

        {local && state ? (
          <>
            <GameSection state={state} />
            <RemoteSection state={state} />
            <TradingSection state={state} />
          </>
        ) : (
          <p className="muted">{t('settings.localOnly')}</p>
        )}

        <section>
          <h3>{t('settings.about')}</h3>
          <p className="muted small">
            Citizen Deck {state?.version} · {t('settings.aboutText')}
          </p>
          {local && state && (
            <>
              <label className="form-row inline">
                <input
                  type="checkbox"
                  checked={state.debug_log}
                  onChange={(e) => post('/api/settings', { debug_log: e.target.checked })}
                />
                <span>{t('settings.debugLog')}</span>
              </label>
              <p className="muted small mono">{state.log_path}</p>
            </>
          )}
          <div className="row">
            {state?.update && (
              <button className="primary" onClick={onShowUpdate}>
                {t('update.available', { version: state.update.version })}
              </button>
            )}
            {local && (
              <>
                <button onClick={checkUpdates} disabled={checkStatus === 'checking'}>
                  {checkStatus === 'checking' ? t('update.checking') : t('update.check')}
                </button>
                <button onClick={() => api('/api/logs/open', { method: 'POST' }).catch(console.error)}>
                  {t('settings.openLogs')}
                </button>
              </>
            )}
          </div>
          {checkStatus === 'upToDate' && <p className="ok small">{t('update.upToDate')}</p>}
          {checkStatus === 'failed' && <p className="warn small">{t('update.failed')}</p>}
        </section>
      </aside>
    </div>
  )
}

function GameSection({ state }: { state: StateView }) {
  const { t } = useTranslation()
  const [passphrase, setPassphrase] = useState('')
  const [path, setPath] = useState(state.channel_override ?? '')
  const cfg = state.game.user_cfg
  return (
    <section>
      <h3>{t('settings.game')}</h3>
      <label className="form-row">
        <span>{t('settings.channel')}</span>
        <select
          value={state.channel_override ?? ''}
          onChange={(e) => post('/api/settings', { channel_path: e.target.value })}
        >
          <option value="">
            {t('settings.auto')}
            {state.game.selected && !state.channel_override ? ` (${state.game.selected.name})` : ''}
          </option>
          {state.game.channels.map((c) => (
            <option key={c.path} value={c.path}>
              {c.name} · {c.path}
            </option>
          ))}
        </select>
      </label>
      <label className="form-row">
        <span>{t('setup.pathLabel')}</span>
        <div className="input-group">
          <input value={path} onChange={(e) => setPath(e.target.value)} placeholder="…\\StarCitizen\\LIVE" />
          <button onClick={() => post('/api/settings', { channel_path: path })}>{t('settings.apply')}</button>
        </div>
      </label>
      <div className="kv">
        <span>{t('settings.telemetry')}</span>
        <span className={cfg.telemetry_enabled ? 'ok' : 'warn'}>
          {cfg.telemetry_enabled ? t('settings.cfgEnabled') : t('settings.cfgDisabled')}
        </span>
        <span>{t('settings.actionsEnabled')}</span>
        <span className={cfg.actions_enabled ? 'ok' : 'muted'}>{cfg.actions_enabled ? t('app.on') : t('app.off')}</span>
        <span>{t('settings.endpoint')}</span>
        <span className="mono">{state.status.addr ?? '—'}</span>
      </div>
      {!cfg.actions_enabled && state.game.selected && (
        <button onClick={() => post('/api/game/enable', { actions: true })}>{t('setup.actions')}</button>
      )}
      <label className="form-row">
        <span>{t('settings.passphrase')}</span>
        <div className="input-group">
          <input type="password" value={passphrase} onChange={(e) => setPassphrase(e.target.value)} autoComplete="off" />
          <button onClick={() => post('/api/settings', { manual_passphrase: passphrase }).then(() => setPassphrase(''))}>
            {t('settings.apply')}
          </button>
          {state.manual_passphrase && (
            <button onClick={() => post('/api/settings', { manual_passphrase: '' })}>{t('settings.clear')}</button>
          )}
        </div>
        {state.manual_passphrase && <small className="muted">{t('settings.passphraseSet')}</small>}
      </label>
      <label className="form-row inline">
        <input type="checkbox" checked={state.demo} onChange={(e) => post('/api/settings', { demo: e.target.checked })} />
        <span>{t('settings.demo')}</span>
      </label>
    </section>
  )
}

function RemoteSection({ state }: { state: StateView }) {
  const { t, i18n } = useTranslation()
  const layouts = useStore((s) => s.layouts)
  const [pair, setPair] = useState<{ code: string; url: string | null; qr?: string } | null>(null)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    if (!state.remote.enabled) setPair(null)
  }, [state.remote.enabled])

  const startPairing = async () => {
    setError(null)
    try {
      const p = await api<{ code: string; url: string | null }>('/api/pair/start', { method: 'POST' })
      const qr = p.url ? await QRCode.toDataURL(p.url, { margin: 1, width: 220, color: { dark: '#05101a', light: '#cfe8f5' } }) : undefined
      setPair({ ...p, qr })
    } catch (e) {
      setError(String(e))
    }
  }

  return (
    <section>
      <h3>{t('settings.remote')}</h3>
      <p className="muted small">{t('settings.remoteIntro')}</p>
      <label className="form-row inline">
        <input
          type="checkbox"
          checked={state.remote.enabled}
          onChange={(e) => post('/api/remote', { enabled: e.target.checked })}
        />
        <span>{t('settings.remoteEnable')}</span>
      </label>
      {state.remote.enabled && (
        <>
          <div className="kv">
            <span>URL</span>
            <span className="mono">{state.remote.url ?? '—'}</span>
          </div>
          <button className="primary" onClick={startPairing}>
            {t('settings.pair')}
          </button>
          {error && <p className="warn">{error}</p>}
          {pair && (
            <div className="pairing">
              {pair.qr && <img src={pair.qr} alt="QR" width={220} height={220} />}
              <div>
                <div className="pair-code">{pair.code}</div>
                <p className="muted small">{t('settings.pairScan')}</p>
                <p className="mono small">{state.remote.url}</p>
              </div>
            </div>
          )}
          <h4>{t('settings.devices')}</h4>
          {state.remote.devices.length === 0 && <p className="muted small">{t('settings.noDevices')}</p>}
          <ul className="devices">
            {state.remote.devices.map((d) => {
              const ruleCount = d.prefs?.rules?.filter((r) => r.enabled).length ?? 0
              return (
                <li key={d.id}>
                  <div className="device-meta">
                    <span>{d.name}</span>
                    <span className="muted small">
                      {t('settings.lastSeen', { when: fmtAgo(d.last_seen_unix, i18n.language) })}
                      {ruleCount > 0 ? ` · ⚡ ${ruleCount}` : ''}
                    </span>
                  </div>
                  <select
                    className="device-layout-select"
                    value={d.prefs?.layout_id ?? ''}
                    aria-label={t('app.layout')}
                    onChange={(e) =>
                      saveRemoteDevicePrefs(d.id, {
                        ...(d.prefs ?? { layout_id: null, auto_switch: true, rules: [] }),
                        layout_id: e.target.value || null,
                      }).catch(console.error)
                    }
                  >
                    <option value="">{t('autoSwitch.autoByScreen')}</option>
                    {layouts.map((l) => (
                      <option key={l.id} value={l.id}>
                        {l.name || t(`layoutNames.${l.id}`, { defaultValue: l.id })}
                      </option>
                    ))}
                  </select>
                  <button className="danger" onClick={() => api(`/api/devices/${d.id}`, { method: 'DELETE' })}>
                    {t('settings.revoke')}
                  </button>
                </li>
              )
            })}
          </ul>
        </>
      )}
    </section>
  )
}

function TradingSection({ state }: { state: StateView }) {
  const { t } = useTranslation()
  const [cargo, setCargo] = useState(state.cargo_scu ? String(state.cargo_scu) : '')
  return (
    <section>
      <h3>{t('settings.trading')}</h3>
      <label className="form-row">
        <span>{t('settings.cargo')}</span>
        <div className="input-group">
          <input type="number" min={0} value={cargo} onChange={(e) => setCargo(e.target.value)} />
          <button onClick={() => post('/api/settings', { cargo_scu: cargo ? Number(cargo) : 0 })}>{t('settings.apply')}</button>
        </div>
      </label>
    </section>
  )
}

/** Shown on the PC until telemetry is enabled. Explains what will change before changing it. */
export function SetupBanner() {
  const { t } = useTranslation()
  const state = useStore((s) => s.state)
  const access = useStore((s) => s.access)
  const [actions, setActions] = useState(true)
  const [done, setDone] = useState(false)
  const [path, setPath] = useState('')
  const [passphrase, setPassphrase] = useState('')
  if (!state || access !== 'local' || state.demo) return null
  const cfg = state.game.user_cfg
  const refused = state.status.connection === 'unauthenticated'
  if (cfg.telemetry_enabled && cfg.passphrase_set && !refused && !done) return null
  if (done && state.status.connection === 'connected') return null

  const channel = state.game.selected
  return (
    <div className="setup card">
      <h2>{t('setup.title')}</h2>
      {refused ? (
        <p className="warn">{t('setup.refused')}</p>
      ) : done ? (
        <p className="ok">{t('setup.restart')}</p>
      ) : channel ? (
        <>
          <p>{t('setup.intro')}</p>
          <p>
            {t('setup.found')} <span className="mono">{channel.path}</span>
          </p>
          <p>{t('setup.willWrite', { file: `${channel.path}\\user.cfg` })}</p>
          <pre className="code">
            {`server.game.telemetry.enabled = 1\nserver.game.telemetry.passphrase = ••••••••\n`}
            {actions && 'server.game.telemetry.trigger.actions.enabled = 1\n'}
          </pre>
          <p className="muted small">{t('setup.passphraseNote')}</p>
          <label className="form-row inline">
            <input type="checkbox" checked={actions} onChange={(e) => setActions(e.target.checked)} />
            <span>{t('setup.actions')}</span>
          </label>
          <p className="muted small">{t('setup.actionsNote')}</p>
          <div className="row">
            <button
              className="primary"
              onClick={() => post('/api/game/enable', { actions }).then(() => setDone(true))}
            >
              {t('setup.enable')}
            </button>
            <button onClick={() => post('/api/settings', { demo: true })}>{t('setup.tryDemo')}</button>
          </div>
        </>
      ) : (
        <>
          <p className="warn">{t('setup.notFound')}</p>
          <label className="form-row">
            <span>{t('setup.pathLabel')}</span>
            <div className="input-group">
              <input value={path} onChange={(e) => setPath(e.target.value)} />
              <button onClick={() => post('/api/settings', { channel_path: path })}>{t('settings.apply')}</button>
            </div>
          </label>
          <label className="form-row">
            <span>{t('setup.manual')}</span>
            <div className="input-group">
              <input type="password" value={passphrase} onChange={(e) => setPassphrase(e.target.value)} />
              <button onClick={() => post('/api/settings', { manual_passphrase: passphrase })}>{t('settings.apply')}</button>
            </div>
          </label>
          <button onClick={() => post('/api/settings', { demo: true })}>{t('setup.tryDemo')}</button>
        </>
      )}
    </div>
  )
}
