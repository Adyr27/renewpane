$ErrorActionPreference = 'Stop'
$flutter = 'C:\flutter_sdk\flutter\bin\flutter.bat'
$adb = Join-Path $env:LOCALAPPDATA 'Android\Sdk\platform-tools\adb.exe'
$emulator = Join-Path $env:LOCALAPPDATA 'Android\Sdk\emulator\emulator.exe'
$env:JAVA_HOME = 'C:\Program Files\Android\Android Studio\jbr'
$env:PATH = "$env:JAVA_HOME\bin;$env:PATH"

$devices = & $adb devices
if (-not ($devices -match 'emulator-5554\s+device')) {
  Write-Host 'Starting Pixel_7 emulator...'
  Start-Process -FilePath $emulator -ArgumentList '-avd', 'Pixel_7', '-no-snapshot-save', '-no-boot-anim' -WindowStyle Minimized
  & $adb wait-for-device
  while ((& $adb -s emulator-5554 shell getprop sys.boot_completed 2>$null).Trim() -ne '1') {
    Start-Sleep -Seconds 2
  }
}

Push-Location "$PSScriptRoot\.."
try {
  & $flutter drive --driver=test_driver/integration_test.dart --target=integration_test/screenshot_suite_test.dart -d emulator-5554 --flavor github --dart-define=DISTRIBUTION=github --dart-define=RENEWPANE_SCREENSHOT_SUITE=true
  if ($LASTEXITCODE -ne 0) { throw "screenshot_suite_test failed with $LASTEXITCODE" }
} finally {
  Pop-Location
}
