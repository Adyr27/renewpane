# Renewpane Android

Flutter mobile client for Renewpane, backed by the shared Rust core (`renewpane_ffi`).

## Development

Set the Java toolchain and host FFI library path when running tests on Windows:

```powershell
$env:JAVA_HOME = "C:\Program Files\Android\Android Studio\jbr"
$env:PATH = "$env:JAVA_HOME\bin;$env:PATH"
$env:RENEWPANE_FFI_PATH = "<repo>\target\debug\renewpane_ffi.dll"

flutter analyze
flutter test
```

## Profile APK

```powershell
flutter build apk --profile
```

## Release Signing Setup

Release builds fail closed if signing configuration is missing. Never use debug keys for release.

1. Create `mobile/android/key.properties` (gitignored) pointing to your release keystore (`.secrets/renewpane-release.jks` outside the repo) with `storeFile` and `keyAlias`.
2. Export the keystore passwords in your shell environment:
   - `RENEWPANE_STORE_PASSWORD`
   - `RENEWPANE_KEY_PASSWORD`
3. Build the signed release APK:

```powershell
powershell -File mobile\tool\build_release_apk.ps1
```
