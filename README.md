<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/media/hero-dark.webp">
  <source media="(prefers-color-scheme: light)" srcset=".github/media/hero-light.webp">
  <img alt="SubRadar — Free Native Liquid Glass Bill and Subscription Tracker for Windows" src=".github/media/hero-dark.webp" width="100%">
</picture>

<br>

<p>
  <a href="https://github.com/Adyr27/subradar/releases/latest"><img src="https://img.shields.io/badge/Download-Windows_10_%2F_11-E2664B?style=flat-square" alt="Download for Windows 10 and 11"></a>
  <img src="https://img.shields.io/badge/Built_With-Pure_Rust_%2B_iced_%2B_wgpu-1E1D1B?style=flat-square" alt="Built with Pure Rust, iced, and wgpu">
  <img src="https://img.shields.io/badge/Telemetry-Zero-6E8A6A?style=flat-square" alt="Zero Telemetry">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-4C93C9?style=flat-square" alt="MIT License"></a>
</p>

<p>
  <a href="#download"><strong>Download</strong></a> &nbsp;|&nbsp;
  <a href="#gallery">Gallery</a> &nbsp;|&nbsp;
  <a href="#why-subradar">Why SubRadar</a> &nbsp;|&nbsp;
  <a href="#privacy-and-offline-mode">Privacy</a> &nbsp;|&nbsp;
  <a href="#build-from-source">Build from Source</a>
</p>

</div>

---

Most bill and subscription trackers ask for your bank password, charge a monthly fee of their own, or sit in a heavy browser tab.

**SubRadar** is a free, open-source Windows app written in pure Rust (`iced`, `wgpu`, custom Liquid Glass shaders, and local SQLite). It runs from one portable `.exe` file, drops to **0% GPU** when idle, and keeps every bill, rent payment, utility, and free trial right on your own computer.

---

## Gallery

<div align="center">
  <table>
    <tr>
      <td width="50%">
        <img src=".github/media/showcase-services.webp" alt="Unified Add Bill modal with custom bill button and 87 global services" width="100%">
      </td>
      <td width="50%">
        <img src=".github/media/showcase-plans.webp" alt="Multi-plan tier picker with local currency pricing" width="100%">
      </td>
    </tr>
    <tr>
      <td width="50%">
        <img src=".github/media/showcase-custom.webp" alt="Custom bill and flexible repeat schedule editor" width="100%">
      </td>
      <td width="50%">
        <img src=".github/media/showcase-appearance.webp" alt="Simplified Appearance and Liquid Glass settings" width="100%">
      </td>
    </tr>
    <tr>
      <td colspan="2" align="center">
        <img src=".github/media/showcase-miniradar.webp" alt="Compact Quick View tray window" width="52%">
      </td>
    </tr>
  </table>
</div>

---

## Why SubRadar

| | **SubRadar** | Cloud Trackers | Self-Hosted Web Apps | Spreadsheets |
|---|---|---|---|---|
| **Price** | Free & MIT | Monthly fee or upsells | Free (needs server) | Free |
| **Bank Login Required** | **No** | Usually yes | No | No |
| **Setup** | **Double-click one `.exe`** | Account + bank link | Docker + web server | Manual formulas |
| **Real-Life Bills & Custom Schedules** | **Rent, utilities, every N days/weeks/months** | Partial | Manual | Manual |
| **Free Trial Protection** | **Countdown, cancel page link, auto-stop option** | Partial | Manual | Manual |
| **Updates & Offline Mode** | **1-click verified updates + Strict Offline toggle** | Cloud-only | Manual pulls | Local file |

---

## What It Does

- **Multi-Plan Global Catalog** — Browse 87 popular streaming, AI, cloud, phone, internet, gaming, and wellness services with real plan tiers (Monthly and Yearly) and local pricing across major currencies.
- **Custom Bills & Flexible Schedules** — Click **+ Add your own bill or trial** to track rent, electricity, water, insurance, or gym dues. Pick Weekly, Every 2 weeks, Monthly, Every 3 months, Yearly, or any custom schedule such as every 10 days or every 6 months.
- **Free Trial Reminders Without Surprise Charges** — Track whether a free trial **Auto-renews after trial** or **Stops automatically**. Open the official cancel page in one click and mark it cancelled when you are done.
- **Monthly Calendar & 7-Day Watch List** — See recurring bills on the exact dates they fall in the month, including biweekly and custom-day repeats, alongside your **Total This Month** and **Total This Year**.
- **1-Click Verified Auto-Updates** — SubRadar quietly checks GitHub Releases on startup (unless Offline Mode is on). When a new release is ready, click **Update & Restart**: it downloads the file, checks its SHA-256 signature against `SHA256SUMS.txt`, swaps the binary safely with automatic rollback if anything fails, and restarts cleanly.
- **160 Currencies & Optional Hours of Work** — Built-in exchange rates work offline out of the box, with an optional manual refresh. You can also turn on **Hours of Work** under **Advanced** settings to see bills in hours of your time.
- **Liquid Glass That Respects Your Hardware** — Four surface themes (`Liquid Glass`, `Smoked Obsidian`, `Warm Paper`, `Stone Studio`), five glass accents, live transparency/blur/roundness controls, Reduced Motion support, and `0%` idle GPU sleep.
- **Native Windows Convenience** — System tray **Quick View** window (`Ctrl+Shift+R`), Windows notifications with Quiet Hours, optional Start with Windows, `.json` backup save/restore, and `.ics` calendar export.

---

## Download

Requires **Windows 10 or Windows 11** (64-bit). No installer, runtime, or admin rights needed.

1. Download **`SubRadar.exe`** from the [Latest Release](https://github.com/Adyr27/subradar/releases/latest).
2. Put `SubRadar.exe` in a normal folder (like `Desktop`, `Downloads`, or `Documents`) so automatic updates can write beside it, then double-click to open.
3. Optional: verify the download yourself against the `SHA256SUMS.txt` file attached to the release:
   ```powershell
   Get-FileHash .\SubRadar.exe -Algorithm SHA256
   ```

### Why did Windows show a blue "Windows protected your PC" box?

Windows SmartScreen shows this notice for almost every free, independent app that does not pay Microsoft for a commercial publisher certificate. It does not mean SubRadar is unsafe. It only means Windows has not seen many people open this new release yet.

**How to open SubRadar in 2 clicks:**
1. Click the small **More info** link on the left side of the blue box.
2. Click the **Run anyway** button that appears at the bottom.

You only need to do this once per version. All source code is right here in this repository if you want to inspect it or build the app yourself.

---

## Privacy and Offline Mode

- **Zero accounts, zero telemetry:** No login, no bank connection, no analytics, and no tracking.
- **Saved on your PC:** Your bills and settings live locally in `%APPDATA%\SubRadar\subradar.db`.
- **Strict Offline Mode:** Turn on **Offline Mode** in **Settings -> Backup & Privacy** to block 100% of internet connections for updates, plan catalog refreshes, and currency rates.
- **Safe links & updates:** Cancel links allow `https://` and `http://` only. Remote catalog refreshes and app updates are pinned to allowlisted GitHub HTTPS hosts and verified with SHA-256 before applying.

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+K` | Focus the Quick Add bar at the top |
| `Ctrl+Shift+R` | Toggle the Quick View tray window (customizable in Settings -> Advanced) |
| `Ctrl+Z` | Undo the last trial marked as cancelled |
| `Esc` | Close open modals |

---

## Build from Source

Requires Rust (`1.88+`) on Windows 10 or Windows 11.

```powershell
git clone https://github.com/Adyr27/subradar.git
cd subradar
cargo test
cargo build --release
```

The portable executable is written to `target\release\SubRadar.exe`. Run the built-in self-check to verify the build:

```powershell
.\target\release\SubRadar.exe --smoke-test
```

---

<div align="center">

If SubRadar saves you from even one forgotten renewal, consider leaving a star so others can find it.

Licensed under [MIT](LICENSE).

</div>
