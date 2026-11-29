# SalahOnTime

A small desktop utility that keeps today's Salah timetable in your system tray
and raises a native notification the moment each prayer time begins.

No account, no backend, no database — just a settings file and one API call a
day.

## Stack

| Layer     | Choice                                  |
| --------- | --------------------------------------- |
| Shell     | [Tauri v2](https://tauri.app) (MIT/Apache-2.0) |
| Core      | Rust — fetching, scheduling, tray, notifications |
| UI        | Vanilla HTML/CSS/JS, no framework, no bundler |
| Times     | [AlAdhan API](https://aladhan.com/prayer-times-api) |
| Places    | [Open-Meteo geocoding](https://open-meteo.com/en/docs/geocoding-api) |
| Auto-locate | [ipwho.is](https://ipwho.is) |

Every service is free and keyless. Nothing is sent anywhere except the
coordinates needed to compute prayer times.

## Running it

```bash
npm install        # fetches the Tauri CLI only
npm run dev        # dev build with hot reload of src/
npm run build      # optimised build + installer
```

`npm` is a build-time tool only. Once installed, the user interacts with the
`.exe`, the tray, and Windows notifications — never with a terminal.

### Prerequisites

- [Rust](https://rustup.rs) (stable, 1.77.2+)
- Windows: MSVC C++ build tools + the WebView2 runtime (preinstalled on
  Windows 10/11)
- Node.js 18+ (to fetch the Tauri CLI)

## How it behaves

**First launch** — the setup screen asks for a location, either detected from
your IP or searched by city name. Picking one saves the settings file and
loads the timetable.

**Normal launch** — settings load from disk, the timetable is fetched once, the
tray icon appears, and the app waits in the background.

**Notifications** — a single background loop wakes every 15 seconds, re-derives
the next prayer from absolute instants, and fires exactly one notification per
prayer. It is deliberately not a timer-per-prayer: this survives sleep,
hibernation, clock changes and timezone changes. A prayer whose time passed
more than 5 minutes ago (machine was asleep) is skipped rather than announced
late.

**Offline** — a failed fetch keeps the last known times, marks them stale, and
shows a banner. It never blanks the timetable.

**Closing the window** hides to the tray. Quitting is an explicit action, from
the tray menu or the Settings screen.

## API strategy

The timetable is fetched once per day, not on a poll. A refresh happens when:

- there is no timetable in memory yet,
- the calendar day has rolled over *at the selected location*,
- the cached data is more than 12 hours old,
- or you ask for one (tray → Refresh Times).

Times are requested with `iso8601=true`, so each prayer arrives as an absolute
instant carrying the location's own UTC offset. The app fetches a three-day
window (yesterday/today/tomorrow in UTC terms) because a location can sit
anywhere from UTC−12 to UTC+14 — this makes "which day is it there" and "what
comes after Isha" exact rather than approximate.

## Settings

Stored as one JSON file, no database:

- Windows — `%APPDATA%\com.salahontime.app\settings.json`
- Linux — `~/.config/com.salahontime.app/settings.json`
- macOS — `~/Library/Application Support/com.salahontime.app/settings.json`

```json
{
  "location": {
    "latitude": 23.8103,
    "longitude": 90.4125,
    "name": "Dhaka",
    "timezone": "Asia/Dhaka"
  },
  "calculationMethod": 3,
  "notificationsEnabled": true,
  "startWithSystem": false,
  "minimizeToTray": true,
  "use24Hour": false
}
```

Prayer times themselves are never written to disk — they live in memory and
refresh daily.

## Other platforms

Windows is the current target, but nothing in the code is Windows-only. The
OS-specific surfaces are all behind cross-platform abstractions:

- **Notifications** — `tauri-plugin-notification` (Windows toast / `notify-send`
  / `NSUserNotification`).
- **Autostart** — `tauri-plugin-autostart` writes a registry `Run` key on
  Windows, a LaunchAgent on macOS, and an XDG `.desktop` entry on Linux.
- **Config path** — resolved through Tauri's `app_config_dir`.
- **TLS** — `rustls` rather than the system TLS stack, so no OpenSSL dependency
  on Linux.

`deb`, `rpm` and `appimage` are already listed as bundle targets. To build on
Arch or Ubuntu you additionally need the WebKitGTK development packages:

```bash
# Ubuntu / Debian
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev

# Arch
sudo pacman -S webkit2gtk-4.1 base-devel curl wget file openssl \
  appmenu-gtk-module libappindicator-gtk3 librsvg xdotool
```



## Layout

```
src/                  index.html, style.css, app.js — the whole UI
src-tauri/src/
  main.rs             entry point
  lib.rs              commands, app setup, window/tray lifecycle
  prayer.rs           AlAdhan + geocoding clients, timetable model
  scheduler.rs        background loop, notification dispatch
  settings.rs         load/save the JSON config
  state.rs            shared in-memory state
  tray.rs             tray icon and menu
docs/PLAN.md          the original design document
```

## Not in this build

By design: no accounts, no cloud sync, no database, no prayer history, no
analytics. See `docs/PLAN.md` §19.

Known gaps to pick up next:

- Only one instance can usefully run at a time; launching a second one is not
  yet prevented.
- A failure to register autostart is logged to stderr but not surfaced in the
  UI.
- Qibla direction, adhan audio, and per-prayer notification toggles are not
  implemented.
