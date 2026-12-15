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
  <a href="https://github.com/Adyr27/renewpane/releases/latest"><img src="https://img.shields.io/badge/Download_v1.3.0-Windows_%26_Android-E2664B?style=flat-square" alt="Download v1.3.0 Windows and Android"></a>
  <img src="https://img.shields.io/badge/Zero_Tracking-100%25_Offline-6E8A6A?style=flat-square" alt="Zero Tracking">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-4C93C9?style=flat-square" alt="MIT License"></a>
</p>

</div>

---

Most bill trackers want your bank login, charge a monthly fee, or fill your inbox with ads. **Renewpane** (v1.3.0) keeps every subscription, rent bill, utility, and free trial on your own Windows PC and Android phone, with no account and no tracking.

## What You Get

- **Calendar & clear totals:** See your month on one grid, check what is due in the next 7 days, and view true monthly and yearly totals at a glance.
- **Free trial alerts & gentle check-ins:** Get warned before a free trial charges you, open its cancel page in one click, and answer *"Still using this?"* reminders before bills repeat.
- **Built-in plans, real bills & payday split:** Pick from 87 popular services or add rent, power, water, insurance, and gym dues, then group bills by each paycheck.
- **1-tap Privacy Frost & 4 calm themes:** Blur every dollar amount with one tap when people are nearby, and switch between 4 calm themes including Liquid Glass and Warm Paper.
- **100% private & offline with two-way backup:** No account or bank password needed. Move your bills between Windows and Android anytime with one `.json` backup file, or export a `.ics` calendar.

## Screenshots

<div align="center">
  <p><img src=".github/media/showcase-android.webp" alt="Renewpane on Android showing Calendar, Privacy Frost, and Payday Split" width="100%"></p>
  <table>
    <tr>
      <td width="50%"><img src=".github/media/showcase-services.webp" alt="Pick from 87 services or add a custom bill in Renewpane" width="100%"></td>
      <td width="50%"><img src=".github/media/showcase-plans.webp" alt="Plan tiers and local pricing in Renewpane" width="100%"></td>
    </tr>
    <tr>
      <td width="50%"><img src=".github/media/showcase-custom.webp" alt="Custom bill and flexible repeat schedule editor" width="100%"></td>
      <td width="50%"><img src=".github/media/showcase-appearance.webp" alt="Themes and Liquid Glass controls in Renewpane" width="100%"></td>
    </tr>
  </table>
</div>

## Download v1.3.0

### Windows (Windows 10 and 11, 64-bit)

1. Download **`Renewpane.exe`** from the [Latest Release](https://github.com/Adyr27/renewpane/releases/latest) and place it in `Desktop`, `Downloads`, or `Documents`, then double-click to open.
2. If Windows shows **"Windows protected your PC"**, click **More info**, then click **Run anyway** (this happens once per version for independent free apps).

### Android (Android 8.0 and newer)

1. Download **`Renewpane-android.apk`** from the [Latest Release](https://github.com/Adyr27/renewpane/releases/latest) and open it on your phone.
2. If Android asks, tap **Settings**, turn on **Allow from this source**, and tap **Install**. You can also add the **4x2 Renewpane home screen widget** to see your next bills without opening the app.

Turn on **Offline Mode** in **Settings -> Backup & Privacy** to block every internet check, including updates and currency rates.

<details>
<summary>For tech folks: verify checksum, architecture &amp; build from source</summary>

- **Windows desktop:** Pure Rust (`iced`, `wgpu` Liquid Glass shaders, bundled `rusqlite`). Stores data in `%APPDATA%\Renewpane\renewpane.db`. Updates verify streaming SHA-256 against `SHA256SUMS.txt` before swapping the executable.
- **Android app:** Flutter UI backed by the shared Rust core via C-ABI (`renewpane-ffi`), with local exact alarms and a 4x2 Jetpack Glance widget.

Verify downloaded files in PowerShell:
```powershell
Get-FileHash .\Renewpane.exe -Algorithm SHA256
Get-FileHash .\Renewpane-android.apk -Algorithm SHA256
```

Build and test Windows from source (Rust 1.88+):
```powershell
git clone https://github.com/Adyr27/renewpane.git
cd renewpane
cargo test
cargo build --release
.\target\release\Renewpane.exe --smoke-test
```

Build and test Android from source (Rust + Android NDK + Flutter):
```powershell
powershell -File mobile\tool\build_rust_android.ps1
cd mobile
flutter test
flutter build apk --profile
# For a signed release APK (requires mobile/android/key.properties and keystore env vars):
powershell -File tool\build_release_apk.ps1
```

</details>

---

If Renewpane saves you from one forgotten renewal, consider leaving a star so others can find it. Licensed under [MIT](LICENSE).
