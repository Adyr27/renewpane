<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/media/hero-dark.webp">
  <source media="(prefers-color-scheme: light)" srcset=".github/media/hero-light.webp">
  <img alt="SubRadar — Free Native Liquid Glass Subscription Tracker for Windows" src=".github/media/hero-dark.webp" width="100%">
</picture>

<br>

<p>
  <a href="https://github.com/Adyr27/subradar/releases/latest"><img src="https://img.shields.io/badge/Download-v1.0.0_Windows-E2664B?style=flat-square" alt="Download v1.0.0 for Windows"></a>
  <img src="https://img.shields.io/badge/Built_With-Rust_%2B_iced_%2B_wgpu-1E1D1B?style=flat-square" alt="Built with Rust, iced, and wgpu">
  <img src="https://img.shields.io/badge/Binary-8.16_MB_Portable-2A2926?style=flat-square" alt="8.16 MB Portable Binary">
  <img src="https://img.shields.io/badge/Telemetry-Zero-6E8A6A?style=flat-square" alt="Zero Telemetry">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-4C93C9?style=flat-square" alt="MIT License"></a>
</p>

<p>
  <a href="#download"><strong>Download</strong></a> &nbsp;&bull;&nbsp;
  <a href="#gallery">Gallery</a> &nbsp;&bull;&nbsp;
  <a href="#why-subradar">Why SubRadar</a> &nbsp;&bull;&nbsp;
  <a href="#privacy--network">Privacy</a> &nbsp;&bull;&nbsp;
  <a href="#build-from-source">Build from Source</a>
</p>

</div>

---

Most subscription trackers ask for your bank password, charge a monthly fee of their own, or idle in a 250 MB browser tab.

**SubRadar** is a free, open-source Windows desktop app written in pure Rust (`iced`, `wgpu`, custom WGSL shaders, and local SQLite). It ships as a single **8.16 MB** portable executable, drops to **0% idle GPU**, and keeps every bill and free trial on your own machine.

---

## Gallery

<div align="center">
  <table>
    <tr>
      <td width="50%">
        <img src=".github/media/showcase-appearance.webp" alt="Liquid Glass Studio and Live Corner Radius controls" width="100%">
      </td>
      <td width="50%">
        <img src=".github/media/showcase-radar.webp" alt="Monochrome Braille Radar backdrop and Trial Bomb countdowns" width="100%">
      </td>
    </tr>
    <tr>
      <td width="50%">
        <img src=".github/media/showcase-services.webp" alt="Add Services modal with 67 offline icons and direct cancel links" width="100%">
      </td>
      <td width="50%">
        <img src=".github/media/showcase-miniradar.webp" alt="System Tray Mini-Radar and Ctrl+K Quick-Type parser" width="100%">
      </td>
    </tr>
  </table>
</div>

---

## Why SubRadar

| | **SubRadar** | Cloud Trackers | Self-Hosted Web Apps | Spreadsheets |
|---|---|---|---|---|
| **Price** | Free & MIT | Monthly fee / upsells | Free (needs server) | Free |
| **Bank Login Required** | **No** | Usually yes | No | No |
| **Setup** | **Double-click one `.exe`** | Account + bank link | Docker / web server | Manual formulas |
| **Footprint** | **8.16 MB native Rust, 0% idle GPU** | Browser / Electron | Container + browser | Browser / Office |
| **Trial Countdowns & Cancel Links** | **Built-in fuse + 1-click defuse** | Partial | Manual | Manual |
| **Offline Mode** | **100% local SQLite + Strict Offline** | Cloud-dependent | Local network | Local file |
| **Hours-of-Work View** | **1-click toggle** | No | No | Manual |

---

## Key Features

- **Quick-Type Bar (`Ctrl+K`)** — Type plain entries like `Adobe 7d trial` or `Netflix 549 PHP 14th` and press Enter to log them right away.
- **Trial Bombs & Cancel Queue** — Free trials arm a live countdown fuse with an embedded cancel page link and one-click defuse (`Ctrl+Z` to undo).
- **Add Services Catalog** — 67 popular streaming, AI, cloud, productivity, music, gaming, and local services bundled offline with crisp vector icons and official cancel links.
- **Monthly Logo Calendar & Next 7 Days Radar** — Spot renewal clusters across the month alongside a tight 7-day watch list.
- **160 Currencies & Hours of Work** — Offline FX rates included (with optional manual refresh), plus a toggle that converts monthly bills into hours of your work time.
- **Custom WGSL Liquid Glass** — Pure GPU per-pixel glass with 4 themes (`Liquid Glass`, `Smoked Obsidian`, `Warm Paper`, `Stone Studio`), 5 tinted glass accents (`Liquid Glass`, `Coral`, `Sage`, `Sky`, `Amber`), optional monochrome `Radar` backdrop, live `Corner Radius` (`0–28px`) and material sliders, 6-spring gliding capsules, Reduced Motion support, and `0%` idle GPU sleep.
- **Native Windows Integration** — System tray Mini-Radar (`Ctrl+Shift+R`), Windows renewal alerts with Quiet Hours, optional Start with Windows, `.json` backup import/export, and `.ics` calendar export.

---

## Download

Requires **Windows 10 or Windows 11** (64-bit). No installer, runtime, or admin rights needed.

1. Download **`SubRadar.exe`** from the [Latest Release](https://github.com/Adyr27/subradar/releases/latest).
2. Double-click `SubRadar.exe` to run it from any folder.
3. Optional: verify the download against the `SHA256SUMS.txt` file attached to the release:
   ```powershell
   Get-FileHash .\SubRadar.exe -Algorithm SHA256
   ```

> **Note:** `SubRadar.exe` is currently unsigned (open-source community build). Windows SmartScreen may show a one-time prompt on first launch — click **More info -> Run anyway**, or build directly from source below.

---

## Privacy & Network

- **Zero telemetry or analytics:** No usage tracking, no crash reporters, and no device identifiers.
- **Local SQLite storage:** All subscriptions and settings stay in `%APPDATA%\SubRadar\subradar.db`.
- **Strict Offline Mode:** Turn on **Strict Offline Mode** in **Settings -> Backup & Data** to block 100% of outbound HTTP requests inside the app's network guard.
- **Optional currency refresh:** Clicking **Refresh Rates** fetches exchange rates from `open.er-api.com` only when Strict Offline Mode is off.
- **Validated cancel links:** Only `http://` and `https://` URLs are allowed to open in your default browser.

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+K` | Focus the Quick-Type bar |
| `Ctrl+Shift+R` | Toggle the Mini-Radar window (customizable in Settings) |
| `Ctrl+Z` | Undo the last defused trial |
| `Esc` | Close open modals |

---

## Build from Source

Requires Rust (`1.80+`) on Windows 10 or Windows 11.

```powershell
git clone https://github.com/Adyr27/subradar.git
cd subradar
cargo test
cargo build --release
```

The portable binary is written to `target\release\SubRadar.exe`. Run the built-in self-check to verify the build:

```powershell
.\target\release\SubRadar.exe --smoke-test
```

---

<div align="center">

If SubRadar saves you from even one forgotten renewal, consider leaving a star so others can find it.

Licensed under [MIT](LICENSE).

</div>
