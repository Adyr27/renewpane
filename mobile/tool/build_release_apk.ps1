$ErrorActionPreference = 'Stop'
$flutter = if (Get-Command flutter -ErrorAction SilentlyContinue) { 'flutter' } else { 'C:\flutter_sdk\flutter\bin\flutter.bat' }
if (-not $env:JAVA_HOME) {
  $jbr = 'C:\Program Files\Android\Android Studio\jbr'
  if (Test-Path $jbr) {
    $env:JAVA_HOME = $jbr
    $env:PATH = "$env:JAVA_HOME\bin;$env:PATH"
  }
}

$keyProps = Join-Path $PSScriptRoot '..\android\key.properties'
if (-not (Test-Path $keyProps) -and (-not $env:RENEWPANE_STORE_PASSWORD -or -not $env:RENEWPANE_KEY_PASSWORD)) {
  throw 'Missing mobile/android/key.properties or RENEWPANE_STORE_PASSWORD / RENEWPANE_KEY_PASSWORD environment variables.'
}

Push-Location "$PSScriptRoot\.."
try {
  & $flutter build apk --release
  if ($LASTEXITCODE -ne 0) { throw "flutter build apk --release failed with $LASTEXITCODE" }
  $dist = Join-Path $PSScriptRoot '..\dist'
  New-Item -ItemType Directory -Force $dist | Out-Null
  Copy-Item 'build\app\outputs\flutter-apk\app-release.apk' (Join-Path $dist 'Renewpane-android.apk') -Force
  Write-Host "Built $dist\Renewpane-android.apk"
} finally {
  Pop-Location
}
