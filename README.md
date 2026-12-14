# SubRadar

SubRadar is a native Windows desktop app for tracking recurring bills and free trials before they charge you. It is written in pure Rust with `iced`, `wgpu`, custom WGSL shaders, and local SQLite storage.

No bank logins, no account walls, and no telemetry.

## Features

- **Offline-first local storage:** All subscriptions and preferences live in a local SQLite database at `%APPDATA%\SubRadar\subradar.db`.
- **Quick-Type bar (`Ctrl+K`):** Type plain entries like `Adobe 7d trial` or `Netflix 549 PHP 14th` and press Enter to add them immediately.
- **Add Services catalog:** Includes 67 common streaming, AI, cloud, productivity, gaming, and local services with embedded vector icons and direct cancel links.
- **Trial Bomb countdowns & Cancel Queue:** Active free trials show a countdown fuse bar, a direct cancel link (`http`/`https` validated), and one-click defuse with `Ctrl+Z` undo.
- **Monthly calendar & Next 7 Days radar:** See upcoming renewal dates on a monthly icon calendar alongside a focused 7-day renewal list.
- **160 currencies & Hours of Work:** Bundled offline FX snapshot with optional manual refresh, plus a toggle to view bills as hours of work based on your hourly rate.
- **GPU Liquid Glass UI:** Custom WGSL shaders with four themes (`Liquid Glass`, `Smoked Obsidian`, `Warm Paper`, `Stone Studio`), optional `Radar` backdrop, glass-native accents (`Liquid Glass`, `Coral`, `Sage`, `Sky`, `Amber`), live corner radius and material sliders, smooth spring animations, Reduced Motion support, and `0%` idle GPU sleep.
- **Windows integration:** System tray Mini-Radar (`Ctrl+Shift+R`), Windows renewal notifications with Quiet Hours, optional Start with Windows, `.json` backup import/export, and `.ics` calendar export.

## Privacy & Network

- **Zero telemetry or analytics:** SubRadar does not collect usage metrics, crash reports, or device identifiers.
- **Strict Offline Mode:** Toggle **Strict Offline Mode** in **Settings -> Backup & Data** to block 100% of outbound network requests.
- **Optional currency rate refresh:** Clicking **Refresh Rates** fetches exchange rates from `open.er-api.com` only when Strict Offline Mode is off.
- **Cancel links:** Only validated `http://` and `https://` URLs can be opened in your default browser.

## Build from Source

Requires Rust (`1.80+`) on Windows 10 or Windows 11.

```powershell
cargo test
cargo build --release
```

The single portable binary is written to `target\release\SubRadar.exe`.

Quick self-check:

```powershell
.\target\release\SubRadar.exe --smoke-test
```

## Keyboard Shortcuts

- `Ctrl+K` — Focus the Quick-Type bar
- `Ctrl+Shift+R` — Toggle the Mini-Radar window (customizable in Settings)
- `Ctrl+Z` — Undo the last defused trial
- `Esc` — Close open panels

## License

[MIT](LICENSE)
