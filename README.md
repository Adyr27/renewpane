<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/media/hero-dark.webp">
  <source media="(prefers-color-scheme: light)" srcset=".github/media/hero-light.webp">
  <img alt="Renewpane on Windows and Android" src=".github/media/hero-dark.webp" width="100%">
</picture>

<br>

<h1>Renewpane</h1>
<p><strong>Never pay for a free trial you forgot. Private bill tracker for Windows and Android.</strong></p>

<p>
  <a href="https://github.com/Adyr27/renewpane/releases/latest"><img src="https://img.shields.io/badge/Download_v2.0.2-Windows_%26_Android-E2664B?style=flat-square" alt="Download v2.0.2 Windows and Android"></a>
  <a href="https://renewpane.pages.dev"><img src="https://img.shields.io/badge/Website-renewpane.pages.dev-2B2B2B?style=flat-square" alt="Renewpane Website"></a>
  <img src="https://img.shields.io/badge/Zero_Tracking-Local--First-6E8A6A?style=flat-square" alt="Zero Tracking Local-First">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-AGPLv3-6E8A6A?style=flat-square" alt="AGPLv3 License"></a>
</p>

</div>

---

Most bill trackers ask for your bank login, charge a monthly fee, or lock sync behind an account. **Renewpane v2.0.2** keeps every subscription, rent bill, utility, and free trial right on your own Windows PC and Android phone. It is free forever, open source under AGPLv3, and built with zero tracking or ads.

| | Renewpane | Typical Paid Trackers |
|---|---|---|
| **Price** | Free forever (AGPLv3) | $5 to $12/month |
| **Bank login required** | Never | Usually required |
| **Cloud account** | None (100% local-first) | Required |
| **PC + Phone sync** | Free encrypted Wi-Fi QR, folder, or WebDAV | Paid tier only |
| **Offline mode** | Built-in Strict Offline Mode | Limited or none |

## What You Get

- **Clear calendar and monthly totals:** See every bill on a rounded-square calendar grid with large official brand icons, check what is due in the next 7 days, and view your monthly and yearly totals at a glance.
- **Free trial alerts and gentle check-ins:** Get warned before a free trial turns into a charge, jump straight to its cancel page in one click, and handle *"Still using this?"* check-ins before bills repeat.
- **87 built-in services, custom bills, and payday split:** Pick from 87 popular services or track rent, electricity, water, insurance, and gym dues. Group upcoming bills by your paydays so nothing catches you short.
- **Light and Dark Liquid Glass:** Choose Light, Dark, or System mode, switch between translucent Liquid Glass and crisp Clean Matte, and pick from 5 glass accents (Clear Glass, Coral, Sage, Sky, or Amber).
- **1-tap Privacy Frost:** Tap the eye button right beside **"This month"** to hide every price on screen when someone sits next to you.
- **Free encrypted sync with zero accounts:** Create a 24-word recovery key, lock your backup file before it ever leaves your device, and sync between Windows and Android over Home Wi-Fi QR, a shared cloud folder (OneDrive, Google Drive, Dropbox, Syncthing), or your own WebDAV server.

## What Changed in v2.0.2

- **Smooth on budget Android phones:** Tested on an entry-level itel A100c (PowerVR Rogue GE8322, 3 GB RAM), v2.0.2 went from 18 FPS to 52-58 FPS with 87% less jank while keeping real GPU Liquid Glass turned on.
- **Lighter GPU rendering:** A single-pass glass card shader and a baked calendar month grid cut extra draw calls without dropping the glass look.
- **Small-screen and nav bar fixes:** Protected the main screen and Add Bill sheet from 3-button Android navigation bar overlap, fixed bill dates on narrow screens, and shipped a clean `Renewpane-android-foss.apk` build with zero Google Play Services.

## Screenshots

<div align="center">
  <p><img src=".github/media/showcase-android.webp" alt="Renewpane v2.0.2 on Android showing Calendar, Privacy Frost, and Payday Split" width="100%"></p>
  <table>
    <tr>
      <td width="50%"><img src=".github/media/showcase-services.webp" alt="Pick from 87 services or add a custom bill in Renewpane" width="100%"></td>
      <td width="50%"><img src=".github/media/showcase-plans.webp" alt="Plan tiers and local pricing in Renewpane" width="100%"></td>
    </tr>
    <tr>
      <td width="50%"><img src=".github/media/showcase-custom.webp" alt="Custom bill and flexible repeat schedule editor" width="100%"></td>
      <td width="50%"><img src=".github/media/showcase-appearance.webp" alt="Light and Dark Liquid Glass controls in Renewpane v2.0.2" width="100%"></td>
    </tr>
  </table>
</div>

## Install Renewpane v2.0.2

### Windows (Windows 10 and 11, 64-bit)

- **GitHub Releases (portable):** Download **`Renewpane.exe`** from the [Latest Release](https://github.com/Adyr27/renewpane/releases/latest), put it in `Downloads`, `Desktop`, or `Documents`, and double-click to open. If Windows shows **"Windows protected your PC"**, click **More info**, then click **Run anyway** (common for independent free apps).
- **Winget** *(manifest in `packaging/winget/`, submitted per release)*:
  ```powershell
  winget install Adyr27.Renewpane
  ```
- **Scoop** *(manifest in `packaging/scoop/`, submitted per release)*:
  ```powershell
  scoop install renewpane
  ```

### Android (Android 8.0 and newer)

- **GitHub Releases:** Download **`Renewpane-android.apk`** from the [Latest Release](https://github.com/Adyr27/renewpane/releases/latest) and open it on your phone. If prompted, allow installs from your browser or file manager. Add the **4x2 home screen widget** to see your next bills without opening the app.
- **Obtainium:** Point Obtainium at `https://github.com/Adyr27/renewpane` to track and install signed releases straight from GitHub.
- **Pure-FOSS APK (`Renewpane-android-foss.apk`):** Prefer a build with zero proprietary Google libraries and no automatic update checks? Grab **`Renewpane-android-foss.apk`** from the [Latest Release](https://github.com/Adyr27/renewpane/releases/latest) or track it in Obtainium.

Turn on **Offline Mode** in **Settings > Backup & Privacy** to block every internet connection, including updates, Wi-Fi/WebDAV sync, plan prices, and exchange rates.

<details>
<summary>For tech folks: encryption, checksums, architecture &amp; build from source</summary>

- **Windows desktop:** Pure Rust (`iced` 0.13, `wgpu` custom WGSL Liquid Glass & Clean Matte shaders, bundled `rusqlite` SQLite schema V5). Data lives in `%APPDATA%\Renewpane\renewpane.db`. Recovery keys and WebDAV passwords are stored only in Windows Credential Manager via `keyring` and never written to SQLite.
- **Android app:** Flutter UI backed by the shared Rust core via C-ABI (`renewpane-ffi`), hardware-backed `AndroidKeyStore` AES-256-GCM secret storage, Apache-2.0 CameraX + ZXing QR scanner (zero GMS/ML Kit), exact local alarms, and a 4x2 widget.
- **Encrypted vault format (`RPNV` v1):** Fixed 58-byte authenticated big-endian header (AAD) with Argon2id (`m=32768 KiB, t=3, p=1`), XChaCha20-Poly1305, and a 24-word BIP-39 recovery key. Supports automatic import of legacy v1.3 `.json` backups.
- **Wi-Fi QR sync:** Ephemeral RFC1918 LAN listener with a 120-second deadline and per-frame XChaCha20-Poly1305 authentication. Closes its port immediately after one sync exchange.
- **Packaging manifests:** Templates live in [`packaging/winget/`](packaging/winget/), [`packaging/scoop/`](packaging/scoop/), and [`packaging/fdroid/`](packaging/fdroid/).

Verify downloaded files in PowerShell:
```powershell
Get-FileHash .\Renewpane.exe -Algorithm SHA256
Get-FileHash .\Renewpane-android.apk -Algorithm SHA256
Get-FileHash .\Renewpane-android-foss.apk -Algorithm SHA256
```

Build and test Windows from source (Rust 1.88+):
```powershell
git clone https://github.com/Adyr27/renewpane.git
cd renewpane
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p renewpane-desktop
.\target\release\Renewpane.exe --smoke-test
```

Build and test Android from source (Rust + Android NDK + Flutter):
```powershell
powershell -File mobile\tool\build_rust_android.ps1 -Mode release
cd mobile
flutter test --concurrency=1
.\android\gradlew.bat -p android :app:verifyFossPurity
powershell -File tool\build_release_apk.ps1
```

</details>

---

Renewpane is free forever and licensed under [AGPLv3](LICENSE) so every fork stays open source. If it saves you from a forgotten renewal, consider leaving a star on GitHub, leaving a voluntary tip on [Buy Me a Coffee](https://buymeacoffee.com/adyyyyr), or visiting **Support Renewpane** inside Settings.
