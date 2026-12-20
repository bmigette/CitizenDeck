// Takes the README screenshots with headless Edge (or Chrome) against a running demo:
//
//   cargo run --manifest-path src-tauri/Cargo.toml -- --headless --demo
//   node scripts/screenshots.mjs [shot-name ...]
//
// Shots are timed against the demo's 120 s loop (the server reports its phase), so the script
// waits for the right moment: docked at Port Tressler, quantum travel, and so on.

import { spawn } from 'node:child_process'
import { existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const BASE = process.env.CITIZEN_DECK_URL ?? process.env.SCC_URL ?? 'http://127.0.0.1:47800'
const OUT = resolve('docs/screenshots')
const PORT = 9333
const BROWSERS = [
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
]
const browserPath = process.env.BROWSER ?? BROWSERS.find(existsSync)
if (!browserPath) throw new Error('No Edge or Chrome found: set BROWSER')

// name, query, [width, height, mobile], demo phase window in seconds [from, to)
const SHOTS = [
  ['command-foot', '?layout=command&lang=en', [1600, 1100, false], [5, 11]],
  ['command-docked', '?layout=command&lang=en', [1600, 1100, false], [17, 30]],
  ['command-quantum', '?layout=command&lang=en', [1600, 1100, false], [63, 69]],
  ['command-combat', '?layout=command&lang=en', [1600, 1100, false], [105, 112]],
  ['command-fr', '?layout=command&lang=fr', [1600, 1100, false], [72, 90]],
  ['tablet', '?layout=command&lang=en', [1024, 1366, true], [17, 30]],
  ['phone-deck', '?layout=deck&lang=en', [430, 932, true], [17, 30]],
  ['phone-dashboard', '?layout=tablet&lang=fr', [430, 932, true], [72, 90]],
  ['edit-mode', '?layout=command&lang=en&edit=1', [1600, 900, false], [17, 30]],
]

const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

async function demoPhase() {
  const res = await fetch(`${BASE}/api/demo`)
  if (!res.ok) throw new Error(`server not reachable at ${BASE}`)
  const { phase } = await res.json()
  if (phase == null) throw new Error('the server is not in demo mode (start it with --demo)')
  return phase
}

/** Minimal Chrome DevTools Protocol client over the page's WebSocket. */
async function cdp(wsUrl) {
  const ws = new WebSocket(wsUrl)
  await new Promise((ok, fail) => {
    ws.onopen = ok
    ws.onerror = fail
  })
  let id = 0
  const pending = new Map()
  ws.onmessage = (ev) => {
    const msg = JSON.parse(ev.data)
    if (msg.id && pending.has(msg.id)) {
      const { ok, fail } = pending.get(msg.id)
      pending.delete(msg.id)
      if (msg.error) fail(new Error(msg.error.message))
      else ok(msg.result)
    }
  }
  return {
    send: (method, params = {}) =>
      new Promise((ok, fail) => {
        const msgId = ++id
        pending.set(msgId, { ok, fail })
        ws.send(JSON.stringify({ id: msgId, method, params }))
      }),
    close: () => ws.close(),
  }
}

const wanted = process.argv.slice(2)
const shots = SHOTS.filter(([name]) => wanted.length === 0 || wanted.includes(name))

mkdirSync(OUT, { recursive: true })
const profile = join(tmpdir(), `citizen-deck-shots-${process.pid}`)
const browser = spawn(
  browserPath,
  ['--headless=new', '--disable-gpu', '--hide-scrollbars', `--remote-debugging-port=${PORT}`, `--user-data-dir=${profile}`, 'about:blank'],
  { stdio: 'ignore' },
)

try {
  let version
  for (let i = 0; i < 50 && !version; i++) {
    await sleep(200)
    version = await fetch(`http://127.0.0.1:${PORT}/json/version`).then((r) => r.json()).catch(() => null)
  }
  if (!version) throw new Error('browser did not start')

  for (const [name, query, [width, height, mobile], [from, to]] of shots) {
    for (;;) {
      const t = await demoPhase()
      if (t >= from && t < to - 4) break
      const wait = t < from ? from - t : 120 - t + from
      console.log(`${name}: waiting ${wait.toFixed(0)} s for demo phase ${from}-${to} s`)
      await sleep(Math.min(wait, 20) * 1000 + 300)
    }
    const target = await fetch(`http://127.0.0.1:${PORT}/json/new?about:blank`, { method: 'PUT' }).then((r) => r.json())
    const page = await cdp(target.webSocketDebuggerUrl)
    await page.send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor: mobile ? 2 : 1,
      mobile,
    })
    if (mobile) await page.send('Emulation.setTouchEmulationEnabled', { enabled: true })
    await page.send('Page.enable')
    await page.send('Page.navigate', { url: `${BASE}/${query}` })
    await sleep(3500)
    const shot = await page.send('Page.captureScreenshot', { format: 'png' })
    const file = join(OUT, `${name}.png`)
    writeFileSync(file, Buffer.from(shot.data, 'base64'))
    console.log(`saved ${file}`)
    page.close()
    await fetch(`http://127.0.0.1:${PORT}/json/close/${target.id}`).catch(() => {})
  }
} finally {
  browser.kill()
  await sleep(500)
  rmSync(profile, { recursive: true, force: true })
}
