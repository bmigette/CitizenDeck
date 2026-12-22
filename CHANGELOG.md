# Changelog

All notable changes to **Citizen Deck** (formerly *SC Companion*) are documented in this file.

## [0.2.5] - 2026-12-22

### Added
- **Layout cloning**: Clone any shared layout with a custom name and fresh widget/tab IDs from the edit bar or the device preferences modal (`⚡`), keeping layouts shared globally rather than forked per device.
- **Server-saved active layout per device**: Each device (PC and every paired phone/tablet) persists its active/default layout preference in `settings.json` via `/api/device/prefs`, and paired devices' active layouts can also be assigned live from **Settings › Phones & tablets**.
- **Event-based automatic layout switching**: Configure ordered per-device auto-switch rules (`⚡`) to switch layouts automatically when entering a specific ship (with UEX ship autocomplete and one-click current-ship fill), changing activity/context, operator mode, master mode, locomotion, vehicle type, crew role, flight state (landed/flying), or armistice zone, with temporary manual override and one-click resume.
- **Android companion app & installable web app**: Added full-screen WebView Android app (`android/`) that discovers the PC on the LAN, keeps the screen awake, and uses the built-in pairing flow, plus 192/512 PNG & maskable web app manifest icons and `apple-touch-icon`.

### Changed
- **Renamed to Citizen Deck**: Renamed the project, desktop app, binary (`citizen-deck`), Tauri identifier (`com.bmigette.citizendeck`), repository (`bmigette/CitizenDeck`), debug log (`%APPDATA%\CitizenDeck\logs\citizen-deck.log`), and backup file (`user.cfg.citizendeck.bak`). Existing `%APPDATA%\SCCompanion` settings, layouts, and browser pairing tokens are automatically migrated on first run.

## [0.2.0] - 2026-12-20

### Added
- **Interactive desktop controls with touch screen support**: Ship status chips (`Master Mode`, `Landing Gear`, `Lights`, `Doors`, `Door Locks`), `Landing Assist` chips (`Gear`, `VTOL`), `Weapons` chips (`Gimbals`, `Staggered Fire`), all `Flight Assists (IFCS)` chips, `Power` system switches (`All Power`, `Engines`, `Weapons`, `Shield Generators`), and toggleable `Single Value` tiles are now clickable/tappable buttons on Windows desktop and touch screens.
- **Cross-device live toggle sync**: Clicking or tapping a toggle on one device (Windows app, phone, or tablet) now updates the state across all connected devices in both Live and Demo modes, and broadcasts press feedback pulses for every triggered action (including momentary actions like `Ping`).
- **Debug file logging (enabled by default)**: Writes timestamped logs to `%APPDATA%\SCCompanion\logs\sc-companion.log` with automatic 5 MB rotation, a runtime toggle in **Settings › About**, and an **Open log folder** shortcut.
- **GitHub release update checker**: Automatically checks `bmigette/SCCompanion` for newer releases on startup and every 6 hours, showing a modal popup on desktop with release notes, **Skip this version**, **Later**, and **Download on GitHub**, plus a manual **Check for updates** button in **Settings › About**.
- **Deck `SCM mode` state tracking**: `SCM mode` and `Stealth mode` deck buttons now automatically display and reflect the active `master_mode` state.

### Changed
- Added `touch-action: manipulation`, pointer press feedback, hover-capable media guards, and touch-friendly hit targets (`any-pointer: coarse`) across buttons, chips, lights, and tabs for smooth Windows touchscreen, tablet, and phone interaction.
- Expanded Demo mode actions and stateful toggle overrides so every dashboard and deck toggle flips real telemetry values across all connected devices.
- Improved enum chip styling so inactive states (`Retracted`, `Closed`, `Unlocked`) visibly distinguish from active states (`Deployed`, `Open`, `Locked`).

## [0.1.1] - 2026-12-20

### Fixed
- Fixed clipped circular ring gauges (`H2 FUEL`, `Q FUEL`, `SHIELDS`, `HULL`) and truncated tile headers on narrow phone Deck layouts.

## [0.1.0] - 2026-12-20

### Added
- Initial Windows release of SC Companion with live Star Citizen 5.0 telemetry dashboards, context-switching split layouts, UEX trade suggestions, customizable multi-device layouts, LAN phone/tablet pairing, Stream Deck–style button deck, EN/FR localization, and Demo mode.
