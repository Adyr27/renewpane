param([ValidateSet('release','debug')][string]$Mode = 'release')
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path "$PSScriptRoot\..\..").Path
$ndk  = Join-Path $env:LOCALAPPDATA 'Android\Sdk\ndk\28.2.13676358'
$bin  = Join-Path $ndk 'toolchains\llvm\prebuilt\windows-x86_64\bin'
$clang = Join-Path $bin 'clang.exe'
$ar    = Join-Path $bin 'llvm-ar.exe'
if (-not (Test-Path $clang)) { throw "Android NDK clang not found at $clang" }
$api = 26
$targets = @(
  @{ triple='aarch64-linux-android';   abi='arm64-v8a';   clangTarget="aarch64-linux-android$api" },
  @{ triple='armv7-linux-androideabi'; abi='armeabi-v7a'; clangTarget="armv7a-linux-androideabi$api" },
  @{ triple='x86_64-linux-android';    abi='x86_64';      clangTarget="x86_64-linux-android$api" }
)
$profile    = if ($Mode -eq 'release') { 'android' } else { 'dev' }
$profileDir = if ($Mode -eq 'release') { 'android' } else { 'debug' }
foreach ($t in $targets) {
  $k = $t.triple.Replace('-','_')
  $K = $k.ToUpper()
  Set-Item "env:CC_$k"     $clang
  Set-Item "env:CFLAGS_$k" "--target=$($t.clangTarget)"
  Set-Item "env:AR_$k"     $ar
  Set-Item "env:CARGO_TARGET_${K}_LINKER" $clang
  Set-Item "env:CARGO_TARGET_${K}_RUSTFLAGS" "-C link-arg=--target=$($t.clangTarget) -C link-arg=-Wl,-z,max-page-size=16384"
  cargo build -p renewpane-ffi --target $t.triple --profile $profile --manifest-path "$repo\Cargo.toml"
  if ($LASTEXITCODE -ne 0) { throw "cargo build failed for $($t.triple)" }
  $dest = Join-Path $repo "mobile\android\app\src\main\jniLibs\$($t.abi)"
  New-Item -ItemType Directory -Force $dest | Out-Null
  Copy-Item "$repo\target\$($t.triple)\$profileDir\librenewpane_ffi.so" "$dest\librenewpane_ffi.so" -Force
  Write-Host "OK $($t.abi)"
}
