# SalahOnTime

A small desktop utility that keeps today's Salah timetable in your system tray
and raises a native notification the moment each prayer time begins.

No account, no backend, no database — just a settings file and a few API calls a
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

`npm run build` signs the update files, so it needs the signing key (see
below) in the environment:

```bash
TAURI_SIGNING_PRIVATE_KEY="$HOME/.tauri/salahontime.key" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" npm run build
```

`npm` is a build-time tool only. Once installed, the user interacts with the
`.exe`, the tray, and Windows notifications — never with a terminal.

### Prerequisites

- [Rust](https://rustup.rs) (stable, 1.77.2+)
- Windows: MSVC C++ build tools + the WebView2 runtime (preinstalled on
  Windows 10/11)
- Node.js 18+ (to fetch the Tauri CLI)

## How it behaves

**Window**: two tabs. *Today* highlights the prayer whose time is in
progress, with the time left until it ends (Fajr ends at sunrise; between
sunrise and Dhuhr it counts down to Dhuhr instead), and shows cards for the
five daily prayers. The bell on each card turns that prayer's
notifications on or off. *Settings* holds the location, calculation method,
Asr school, reminder lead time, clock format, and the startup and tray options.

**Tray**: the icon's tooltip shows the next prayer. Clicking the icon opens
a small popover above it with the current prayer and the time left, plus Open
and Quit. It closes when it loses focus or on Esc.

**First launch** opens Settings. Search for a city or use your network
location; the timetable loads as soon as you pick one.

**Notifications**: a single background loop wakes every 5 seconds,
re-derives everything from absolute instants, and sends an optional reminder
before each enabled prayer plus one when it begins. It is deliberately not a
timer per prayer, so it survives sleep, hibernation, clock changes and timezone
changes. An alert more than a few minutes late (the machine was asleep) is
skipped rather than sent late.

**Offline**: a failed fetch keeps the last known times, marks them as offline,
and retries every minute. It never blanks the timetable.

**Closing the window** hides it to the tray, unless you turn that off in
Settings. Quit from the tray menu.

## API strategy

The timetable is fetched once per day, not on a poll. A refresh happens when:

- there is no timetable in memory yet,
- the calendar day has rolled over *at the selected location*,
- the cached data is more than 12 hours old,
- or you press Retry after a failed fetch.

Times are requested with `iso8601=true`, so each prayer arrives as an absolute
instant carrying the location's own UTC offset. The app fetches yesterday,
today and tomorrow *at the location*, which may be a day ahead of or behind
UTC. That makes "which day is it there" and "what comes after Isha" exact.

## Settings

Stored as one JSON file, no database:

- Windows — `%APPDATA%\com.salahontime.app\settings.json`
- Linux — `~/.config/com.salahontime.app/settings.json`
- macOS — `~/Library/Application Support/com.salahontime.app/settings.json`

```json
{
  "location": {
    "name": "Dhaka",
    "region": "Dhaka Division, Bangladesh",
    "latitude": 23.8103,
    "longitude": 90.4125
  },
  "calculationMethod": 3,
  "asrSchool": 0,
  "preAlertMinutes": 10,
  "prayerAlerts": { "fajr": true, "dhuhr": true, "asr": true, "maghrib": true, "isha": true },
  "use24Hour": false,
  "startWithSystem": false,
  "minimizeToTray": true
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



## Releases and updates

Installed copies check GitHub Releases on their own (30 s after start, then
every 6 hours), show a banner when a newer version is out, and install it when
you click **Install & restart**. System settings has a **Check for updates**
button too.

To ship a release:

1. Bump `version` in `src-tauri/Cargo.toml` and `package.json`.
2. Commit, tag and push: `git tag v0.4.0 && git push --follow-tags`.

`.github/workflows/release.yml` then builds Windows and Linux, signs the
update files, and publishes the release with `latest.json`, the file the app
reads to find updates.

Updates are signed. The public key is `plugins.updater.pubkey` in
`src-tauri/tauri.conf.json`. The private key lives outside the repo
(`~/.tauri/salahontime.key`) and in the repository secret
`TAURI_SIGNING_PRIVATE_KEY`. Keep a backup of it: without it you can't sign
updates, and installed copies will refuse updates signed with any other key.

## Layout

```
src/                  the window (index.html, app.js) and the tray popover
                      (tray.html, tray.js); shared.js holds what both use.
                      They only render snapshots sent by Rust and save settings.
src-tauri/src/
  main.rs             entry point
  lib.rs              commands, app setup, window lifecycle
  prayer.rs           AlAdhan, geocoding and IP lookup clients; timetable model
  scheduler.rs        background loop: fetching and notifications
  settings.rs         load/save the JSON config
  state.rs            shared in-memory state and the snapshot sent to the window
  tray.rs             tray icon and popover placement
  updater.rs          update checks against GitHub Releases, and install
```

## Not in this build

By design: no accounts, no cloud sync, no database, no prayer history, no
analytics.

Known gaps to pick up next:

- A failure to register autostart is logged to stderr but not shown in the UI.
- Qibla direction, adhan audio, and per-prayer time adjustments are not
  implemented.
