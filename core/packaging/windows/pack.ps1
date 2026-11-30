# Unsigned Windows zip (and Inno Setup installer when iscc is on PATH).
# Run from anywhere:  powershell -File core/packaging/windows/pack.ps1
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $PSScriptRoot))
if (-not (Test-Path (Join-Path $PSScriptRoot "..\..\Cargo.toml"))) {
    $Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
} else {
    $Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
}
$Release = Join-Path $Root "target\release"
$Exe = Join-Path $Release "1idm.exe"
if (-not (Test-Path $Exe)) {
    throw "missing $Exe - build with: cargo build --release"
}
$Stage = Join-Path $env:TEMP ("1idm-pack-" + [guid]::NewGuid().ToString("n"))
New-Item -ItemType Directory -Path $Stage | Out-Null
try {
    Copy-Item $Exe $Stage
    foreach ($name in @(
        "torrent-rasterbar.dll", "libssl-3-x64.dll", "libcrypto-3-x64.dll",
        "ffmpeg.exe", "ffprobe.exe"
    )) {
        $p = Join-Path $Release $name
        if (Test-Path $p) { Copy-Item $p $Stage }
    }
    Get-ChildItem $Release -Filter "av*.dll" -ErrorAction SilentlyContinue | Copy-Item -Destination $Stage
    Get-ChildItem $Release -Filter "sw*.dll" -ErrorAction SilentlyContinue | Copy-Item -Destination $Stage
    $Zip = Join-Path $Release "1idm-windows-x64.zip"
    if (Test-Path $Zip) { Remove-Item $Zip }
    Compress-Archive -Path (Join-Path $Stage "*") -DestinationPath $Zip
    Write-Host "wrote $Zip (unsigned)"
} finally {
    Remove-Item -Recurse -Force $Stage
}
$Iscc = Get-Command iscc -ErrorAction SilentlyContinue
if ($Iscc) {
    & $Iscc.Source (Join-Path $PSScriptRoot "1idm.iss")
} else {
    Write-Host "iscc not on PATH; skipped Inno Setup installer"
}
