<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/media/hero-dark.webp">
  <source media="(prefers-color-scheme: light)" srcset=".github/media/hero-light.webp">
  <img alt="Renewpane: Subscriptions & Free Trials, Offline" src=".github/media/hero-dark.webp" width="100%">
</picture>

<br>

<h1>Renewpane</h1>
<p><strong>Subscriptions &amp; Free Trials, Offline.</strong></p>

<p>
  <a href="https://github.com/Adyr27/renewpane/releases/latest"><img src="https://img.shields.io/badge/Download-Windows_10_%2F_11-E2664B?style=flat-square" alt="Download for Windows 10 and 11"></a>
  <img src="https://img.shields.io/badge/Telemetry-Zero-6E8A6A?style=flat-square" alt="Zero Telemetry">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-4C93C9?style=flat-square" alt="MIT License"></a>
</p>

</div>

---

Most bill trackers want your bank password, charge a monthly fee, or live in a noisy browser tab.

**Renewpane** is a free Windows app that keeps every subscription, rent bill, utility, and free trial right on your own PC. It opens from a single file, asks for no account, and uses zero internet when you want it offline.

## What You Get

- **Spot renewals early.** View your monthly calendar, 7-day upcoming list, and true monthly and yearly totals at a glance.
- **Catch free trials in time.** See a clear countdown before a trial charges you, open its cancel page in one click, and mark it cancelled.
- **Track real-life bills too.** Pick from 87 built-in services or add rent, power, water, insurance, or gym dues on any repeat schedule.
- **Keep everything private.** No login, no bank link, and no ads. Save or restore your list as a `.json` backup or export a `.ics` calendar anytime.

## Screenshots

<div align="center">
  <table>
    <tr>
      <td width="50%"><img src=".github/media/showcase-services.webp" alt="Add Bill service picker in Renewpane" width="100%"></td>
      <td width="50%"><img src=".github/media/showcase-plans.webp" alt="Plan tier and currency picker in Renewpane" width="100%"></td>
    </tr>
    <tr>
      <td width="50%"><img src=".github/media/showcase-custom.webp" alt="Custom bill and flexible schedule editor" width="100%"></td>
      <td width="50%"><img src=".github/media/showcase-appearance.webp" alt="Appearance and Liquid Glass settings" width="100%"></td>
    </tr>
  </table>
</div>

## Download for Windows

Works on **Windows 10 and Windows 11** (64-bit). No installer or admin password needed.

1. Download **`Renewpane.exe`** from the [Latest Release](https://github.com/Adyr27/renewpane/releases/latest).
2. Put `Renewpane.exe` in a regular folder like `Desktop`, `Downloads`, or `Documents`, then double-click it to start.

**If Windows shows a blue "Windows protected your PC" box:**
Windows shows that message for almost any free app made by an independent developer without a paid Microsoft certificate. Click **More info**, then click **Run anyway**. You only do this once per version.

## Privacy & Shortcuts

- Your bills stay on your PC in `%APPDATA%\Renewpane\renewpane.db`.
- Turn on **Offline Mode** in **Settings -> Backup & Privacy** to block every internet check, including updates and currency rates.
- Helpful keys: `Ctrl+K` to quick-add a bill, `Ctrl+Shift+R` for the compact tray view, `Ctrl+Z` to undo cancelling a trial, and `Esc` to close popups.

<details>
<summary>For tech folks: verify checksum, architecture &amp; build from source</summary>

Renewpane is written in pure Rust (`iced`, `wgpu`, custom WGSL Liquid Glass shaders, and bundled `rusqlite`) and drops to 0% GPU when animations settle. Updates are verified with streaming SHA-256 against `SHA256SUMS.txt` before swapping the executable.

Verify a downloaded binary in PowerShell:
```powershell
Get-FileHash .\Renewpane.exe -Algorithm SHA256
```

Build and test from source (requires Rust 1.88+ on Windows):
```powershell
git clone https://github.com/Adyr27/renewpane.git
cd renewpane
cargo test
cargo build --release
.\target\release\Renewpane.exe --smoke-test
```

</details>

---

If Renewpane saves you from one forgotten renewal, consider leaving a star so others can find it. Licensed under [MIT](LICENSE).
