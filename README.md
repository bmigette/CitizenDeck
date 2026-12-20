<p align="center">
  <img src="public/logo.svg" width="96" alt="Citizen Deck logo">
</p>

<h1 align="center">Citizen Deck</h1>

<p align="center">
  <b>Live dashboards and a remote button deck for Star Citizen, powered by the official game telemetry.</b><br>
  Ship status, contracts, wallet, quantum trips and trade suggestions on your second screen, tablet or phone.<br>
  English · Français
</p>

![Command layout during a quantum jump: the Quantum tab opened by itself](docs/screenshots/command-quantum.png)

## Features

- **Screens that follow the game**: the Command layout puts context tabs on the left (On foot, Flight, Quantum, Combat, Mining, Salvage) and always-visible information on the right (location, wallet, contract, trade, events). The tab matching what you are doing opens by itself: board your ship and Flight opens, start a quantum jump and Quantum opens, switch to gunnery mode and Combat opens.

- **Live ship status**: hull, shield faces, power systems, warning panel (master caution), flight instruments, fuel and boost, weapons and countermeasures, flight assists.
- **Player status**: health, blood oxygen, hunger, thirst, body temperature, heart rate, environment (helmet needed?), CrimeStat, jurisdiction, armistice zone.
- **Wallet**: aUEC balance, gain or loss this session, and aUEC per hour.
- **Tracked contract**: title, giver, current objective, progress and time left.
- **Quantum travel**: destination, ETA, distance left, spool and calibration.
- **Trade suggestions**: when you dock, land, or set a quantum route, it shows the most profitable commodities to buy there and where to sell them (place, planet or moon, system and distance), sized to your ship's cargo and your wallet (prices from [UEX Corp](https://uexcorp.space)).
- **Event log**: arrivals, quantum jumps, contract progress, deaths and CrimeStat, shared by every device.
- **Customizable layouts**: drag and resize widgets, add or remove them, and keep several layouts (Command, cockpit, tablet, deck…). Widgets adapt their content to their size.
- **Phone and tablet remote**: open the same dashboards on any device on your home network, with Stream Deck–style buttons (landing gear, doors, lights, power, flight assists…). A layout edited on one device updates on all of them.
- **Zero configuration**: finds the game automatically (RSI Launcher data, common install folders) and turns telemetry on in `user.cfg` for you, after asking.
- **Localized**: English and French, following your system language. Numbers, dates and units use your locale.
- **Demo mode**: a generated two-minute trip, so you can try everything without the game.

## Screenshots

| On foot | Docked: Flight tab, trade suggestions |
|---|---|
| ![On foot](docs/screenshots/command-foot.png) | ![Docked](docs/screenshots/command-docked.png) |

| Combat: gunnery mode opens the Combat tab | En français |
|---|---|
| ![Combat](docs/screenshots/command-combat.png) | ![French](docs/screenshots/command-fr.png) |

| Tablet | Phone: button deck | Phone: dashboard |
|---|---|---|
| ![Tablet](docs/screenshots/tablet.png) | ![Phone deck](docs/screenshots/phone-deck.png) | ![Phone dashboard](docs/screenshots/phone-dashboard.png) |

Edit mode: drag, resize, configure and add widgets, and manage layouts.

![Edit mode](docs/screenshots/edit-mode.png)

## How it works

Star Citizen 5.0 ships a local **telemetry service**: a gRPC stream on `127.0.0.1:2942`, protected by a passphrase, that sends the game state about 20 times a second. Citizen Deck is a small Rust app (Tauri) built on CIG's official [Star Citizen SDK](https://github.com/cig-oss/starcitizen-sdk) crates:

```
Star Citizen ──gRPC 127.0.0.1:2942──▶ Citizen Deck (Rust)
                                       ├─ field catalog: values, units, warning levels (same as StarDeck)
                                       ├─ event log, session stats
                                       ├─ UEX price cache (hourly)
                                       └─ HTTP + WebSocket server
                                            ├─ 127.0.0.1:47800 ──▶ desktop window
                                            └─ LAN :47801 (opt-in, paired devices only) ──▶ phones, tablets
```

The desktop window and your phone run the same web UI (React + TypeScript), so every widget works everywhere.

## Getting started

### Install

Download the installer from the [Releases](https://github.com/bmigette/CitizenDeck/releases) page, or [build it yourself](#build-from-source). Windows 10 or 11 is required (WebView2 is built in).

### First run

1. Start Citizen Deck. It finds your Star Citizen install (for example `C:\Program Files\Roberts Space Industries\StarCitizen\LIVE`).
2. The **Turn on game telemetry** card shows exactly what it will add to `user.cfg` in that folder:
   ```ini
   server.game.telemetry.enabled = 1
   server.game.telemetry.passphrase = <generated for you>
   server.game.telemetry.trigger.actions.enabled = 1   ; only if you allow deck buttons
   ```
   Your existing `user.cfg` is backed up once as `user.cfg.citizendeck.bak`. Click **Enable telemetry**.
3. Start (or restart) Star Citizen. The status badge turns **Live** when you load into the universe.

If the game is somewhere unusual, pick the channel folder in **Settings › Game**. If you set your own passphrase in the game (**Options › Comms, FOIP, VR & Head Tracking**), you can paste it there instead.

### Phones and tablets

1. On the PC: **Settings › Phones & tablets** › turn on **Allow paired devices on the local network**. Windows Firewall asks whether to allow Citizen Deck: allow it on **private** networks.
2. Click **Pair a device** and scan the QR code with your phone, or open the address shown and type the 6-digit code.
3. On the phone, use your browser's "Add to Home Screen" for a full-screen app, or install the Android app (below).

Each device keeps its own token.

#### Android app

`CitizenDeck-<version>.apk` (on the [Releases](https://github.com/bmigette/CitizenDeck/releases) page) opens the same page full screen, keeps the screen on, and can find your PC on the network by itself. Install it (allow installing from unknown sources when Android asks), open it, tap **Find my PC** (or type the address shown on the PC), then enter the pairing code. Press Back to reload or change the PC address.

#### Why can't my browser install it as an app?

Browsers only install web apps served over HTTPS, and Citizen Deck is served over plain HTTP on your home network. Chrome, Edge and Brave still offer **Add to Home screen**, which opens the page in the browser. To get a real full-screen app from the browser instead, open `chrome://flags` (`brave://flags` in Brave), enable **Insecure origins treated as secure**, add the address shown on the PC (for example `http://192.168.1.10:47801`), and restart the browser: **Install app** then appears in the menu. You can revoke a device at any time in the same settings section.

### Context tabs

Each tab of a split layout has a **Show when** setting. Citizen Deck detects the context from telemetry:

| Context | Detected when |
|---|---|
| On foot | you are not seated in a vehicle (EVA included) |
| Flight | you are seated in a vehicle |
| Quantum | the quantum drive is aligning or traveling |
| Combat | your seat is in gunnery, turret or missile mode |
| Mining | your seat is in mining mode |
| Salvage | your seat is in salvage mode |
| Menus | no character is loaded, or a game menu is open |

When no tab is made for Quantum, Combat, Mining or Salvage, the Flight tab shows. Click any tab to look at it: it stays open until the context changes, or click **↺ Follow game**. A green dot marks the tab that matches the game. The telemetry has no mining laser or salvage beam data yet, so the Mining and Salvage tabs start with ship, power and shield widgets; add whatever you like.

### Layouts and widgets

Click **✎** to edit the current layout:

- drag widgets by their body and resize them from the bottom-right corner;
- **⚙** configures a widget (for example, which action a button sends or which value a tile shows), and **✕** removes it;
- **＋ Add widget** adds any of the 21 widgets; **＋ Split dashboard**, **＋ Dashboard** and **＋ Button deck** create layouts;
- in a split layout, each side has its own **＋ Add widget**; **＋ Tab** adds a tab, and the bar above a tab sets its name, when it shows, its order, and the width of the tabs side.

Layouts are stored on the PC (`%APPDATA%\CitizenDeck\layouts.json`), so you can edit them from any device and they update everywhere. Each device remembers which layout it shows.

Available widgets: Ship, Shields & hull, Power, Warning panel, Flight, Landing assist, Fuel & boost, Quantum travel, Vitals, Wallet, Contract, Location, Trade opportunities, Environment, Weapons, Flight assists, Event log, Performance (needs `server.game.telemetry.debug.displayinfo = 1`), Single value (any of the 160+ telemetry values), Clock, Action button.

### Trade suggestions

When you are at a station, city or outpost (or quantum-traveling to one), the Trade widget matches the place to UEX commodity terminals and lists:

- **Buy here, sell there**: the best margin per SCU, with the best place in the same system to sell (with its planet or moon, system and distance from you), and the profit for a full hold. Cargo size comes from your ship (UEX vehicle data); purchases are limited to your wallet. You can override the cargo size in **Settings › Trading**.
- **Best prices to sell here**: the commodities this place buys at the best price in the system.

Citizen Deck downloads the whole UEX price table every hour, and a table of distances between orbits once a week, and does the matching on your PC. **Your location is never sent to UEX.**

## Privacy, security and fair play

- Telemetry stays on your PC. Remote access is **off by default**, works only on your local network, and requires pairing. There is no cloud service.
- The local server only answers the app's own window: requests from other websites are rejected (Origin and Host checks).
- Buttons follow the [Star Citizen Developer Terms](https://github.com/cig-oss/starcitizen-sdk): **one press sends one action**, there are no macros, and nothing is ever triggered automatically from telemetry. Displays update by themselves; actions never do.
- Free and non-commercial. Not affiliated with Cloud Imperium Games.

## Build from source

The Android app is built separately, without Gradle: install a JDK 17 and the Android SDK (`platforms;android-35`, `build-tools;35.0.0`), then run `bash android/build.sh`. The signing key is created once in `~/.android`; keep it to sign updates.

Prerequisites:

- [Rust](https://rustup.rs) 1.88 or later
- [Node.js](https://nodejs.org) 20 or later
- The Protocol Buffers compiler `protoc` on your `PATH` (`winget install Google.Protobuf`)

```sh
npm install
npm run app        # desktop app with hot reload
npm run release    # installer in src-tauri/target/release/bundle/nsis
```

Without the game:

```sh
npm run demo       # server only, generated data: open http://127.0.0.1:47800
```

Regenerate the README screenshots while the demo runs (needs Edge or Chrome):

```sh
npm run screenshots
```

The app also accepts `--headless` (no window; useful on a second PC or for development) and `--demo`.

### Project layout

```
src-tauri/src/
  main.rs        app start, window
  app.rs         shared state, game watcher, frame pump
  game.rs        install detection, user.cfg, Game.log
  telemetry.rs   telemetry task (live or demo), game actions
  snapshot.rs    frames → JSON with CIG's field catalog
  events.rs      event log
  uex.rs         UEX prices, orbit distances, trade suggestions
  layouts.rs     layout store (+ default_layouts.json, new defaults merged once)
  server.rs      HTTP/WebSocket API, pairing, access control
  demo.rs        demo trip generator
src/
  widgets/       all widgets and the widget registry
  components/    dashboard grid, split view and tabs, settings, pairing
  context.ts     game context detection (on foot, flight, quantum, combat…)
  locales/       en.json, fr.json
```

### Adding a language

Copy `src/locales/en.json` to `<code>.json`, translate it, and register it in `src/i18n.ts`. Telemetry values without a translation fall back to the English labels from CIG's field catalog.

## Limitations

- The game only shares the **tracked** contract, not your whole contract list.
- The telemetry schema can change with each game patch. Citizen Deck pins the SDK version that matches the game (`src-tauri/Cargo.toml`).
- Trade suggestions are only as fresh as UEX's community-reported prices.

## Credits

- [Cloud Imperium Games](https://robertsspaceindustries.com) for the telemetry service, SDK and field catalog.
- [UEX Corp](https://uexcorp.space) for commodity, terminal and vehicle data.
- Inspired by [SCLogMate](https://github.com/gOOvER/SCLogMate) and StarDeck.

## License

MIT for this repository's code; see [LICENSE](LICENSE), which also explains the Star Citizen SDK terms that apply to builds.
