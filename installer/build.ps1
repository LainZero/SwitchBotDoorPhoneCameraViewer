# 配布用の exe とインストーラーをビルドする。
# 必要なもの: Rust (x86_64-pc-windows-gnu)、MinGW-w64 (g++ / objdump)、Inno Setup 6
# 通常の cargo build の exe は libstdc++-6.dll などに依存し、他の PC では起動しない。
# ここではそれらを静的リンクした exe を target\dist に作り、インストーラーに入れる。
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$target = "x86_64-pc-windows-gnu"
$dist = Join-Path $root "target\dist"
$exe = Join-Path $dist "$target\release\switchbot_doorphone_viewer.exe"

$iscc = @(
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup 6 (ISCC.exe) が見つかりません" }

$libstdcxx = & g++ "-print-file-name=libstdc++.a"
if (-not (Test-Path $libstdcxx)) { throw "libstdc++.a が見つかりません" }
$libDir = Split-Path (Resolve-Path $libstdcxx).Path
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE ".cargo" }

# 空白を含むパスでも壊れないよう、区切りが 0x1F の CARGO_ENCODED_RUSTFLAGS を使う。
# remap は、ビルドした PC のユーザー名などのパスを exe に残さないためのもの
$flags = @(
    "-Lnative=$libDir",
    "-Clink-arg=-static",
    "-Cstrip=symbols",
    "--remap-path-prefix=$cargoHome=cargo",
    "--remap-path-prefix=$root=src"
)
$saved = @{ CXXSTDLIB = $env:CXXSTDLIB; CARGO_ENCODED_RUSTFLAGS = $env:CARGO_ENCODED_RUSTFLAGS }
Push-Location $root
try {
    $env:CXXSTDLIB = "static=stdc++"
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1F
    & cargo build --release --locked --target $target --target-dir $dist
    if ($LASTEXITCODE -ne 0) { throw "cargo build に失敗しました" }
} finally {
    Pop-Location
    foreach ($name in $saved.Keys) { [Environment]::SetEnvironmentVariable($name, $saved[$name]) }
}

# MinGW の DLL への依存が残っていれば、配布できないので中止する
$imports = & objdump -p $exe | Select-String "DLL Name:"
if (-not $imports) { throw "exe の依存 DLL を確認できません" }
$bad = $imports | Select-String "libstdc|libgcc|libwinpthread"
if ($bad) { throw "MinGW の DLL に依存しています: $bad" }

& $iscc /Qp "/DSourceExe=$exe" (Join-Path $PSScriptRoot "setup.iss")
if ($LASTEXITCODE -ne 0) { throw "インストーラーの作成に失敗しました" }

$version = (Get-Item $exe).VersionInfo.ProductVersion
$setup = Get-Item (Join-Path $root "target\installer\SwitchBotDoorPhoneCameraViewer-v$version-setup.exe")
"{0}  {1:N2} MB" -f $setup.FullName, ($setup.Length / 1MB)
