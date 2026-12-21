$ErrorActionPreference = 'Stop'
$flutter = if (Get-Command flutter -ErrorAction SilentlyContinue) { 'flutter' } else { 'C:\flutter_sdk\flutter\bin\flutter.bat' }
if (-not $env:JAVA_HOME) {
  $jbr = 'C:\Program Files\Android\Android Studio\jbr'
  if (Test-Path $jbr) {
    $env:JAVA_HOME = $jbr
    $env:PATH = "$env:JAVA_HOME\bin;$env:PATH"
  }
}

$envFile = if ($env:RENEWPANE_ENV_FILE) { $env:RENEWPANE_ENV_FILE } else {
  $dir = (Resolve-Path "$PSScriptRoot\..").Path
  while ($dir -and -not (Test-Path (Join-Path $dir '.env'))) {
    $parent = Split-Path -Parent $dir
    if ($parent -eq $dir) { $dir = $null } else { $dir = $parent }
  }
  if ($dir) { Join-Path $dir '.env' } else { '' }
}
if ((-not $env:RENEWPANE_STORE_PASSWORD -or -not $env:RENEWPANE_KEY_PASSWORD) -and $envFile -and (Test-Path $envFile)) {
  foreach ($line in [System.IO.File]::ReadLines($envFile)) {
    if ($line -match '^\s*(RENEWPANE_STORE_PASSWORD|RENEWPANE_KEY_PASSWORD)\s*=\s*(.+?)\s*$') {
      $val = $Matches[2].Trim('"').Trim("'")
      [System.Environment]::SetEnvironmentVariable($Matches[1], $val, 'Process')
    }
  }
}

$keyProps = Join-Path $PSScriptRoot '..\android\key.properties'
if (-not (Test-Path $keyProps) -or -not $env:RENEWPANE_STORE_PASSWORD -or -not $env:RENEWPANE_KEY_PASSWORD) {
  throw 'Missing mobile/android/key.properties or RENEWPANE_STORE_PASSWORD / RENEWPANE_KEY_PASSWORD environment variables.'
}

Push-Location "$PSScriptRoot\.."
try {
  & .\android\gradlew.bat -p android :app:verifyFdroidPurity
  if ($LASTEXITCODE -ne 0) { throw "verifyFdroidPurity failed with $LASTEXITCODE" }

  $dist = Join-Path $PSScriptRoot '..\dist'
  New-Item -ItemType Directory -Force $dist | Out-Null

  & $flutter build apk --release --flavor github --dart-define=DISTRIBUTION=github
  if ($LASTEXITCODE -ne 0) { throw "flutter build apk (github) failed with $LASTEXITCODE" }
  Copy-Item 'build\app\outputs\flutter-apk\app-github-release.apk' (Join-Path $dist 'Renewpane-android.apk') -Force
  Write-Host "Built $dist\Renewpane-android.apk"

  & $flutter build apk --release --flavor fdroid --dart-define=DISTRIBUTION=fdroid
  if ($LASTEXITCODE -ne 0) { throw "flutter build apk (fdroid) failed with $LASTEXITCODE" }
  Copy-Item 'build\app\outputs\flutter-apk\app-fdroid-release.apk' (Join-Path $dist 'Renewpane-android-fdroid.apk') -Force
  Write-Host "Built $dist\Renewpane-android-fdroid.apk"
} finally {
  Pop-Location
}
