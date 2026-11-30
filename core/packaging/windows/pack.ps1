# Unsigned Windows packages: always a zip; an Inno Setup installer when iscc is found;
# an MSI when the WiX tool (wix) is on PATH.
# Run from anywhere:  powershell -File core/packaging/windows/pack.ps1
$ErrorActionPreference = "Stop"
$Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$Release = Join-Path $Root "target\release"
$Exe = Join-Path $Release "1idm.exe"
if (-not (Test-Path $Exe)) {
    throw "missing $Exe - build with: cargo build --release"
}

# The root .version file holds the version number, e.g. 0.1.0.
$VersionFile = Join-Path (Split-Path -Parent $Root) ".version"
$Version = "0.1.0"
if (Test-Path $VersionFile) {
    $line = Get-Content $VersionFile | Where-Object { $_.Trim() -and -not $_.Trim().StartsWith("#") } | Select-Object -First 1
    if ($line) { $Version = ($line.Trim() -replace "^VERSION=", "") }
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

    $Wix = Get-Command wix -ErrorAction SilentlyContinue
    if ($Wix) {
        $Msi = Join-Path $Release "1idm-windows-x64.msi"
        Push-Location $PSScriptRoot
        try {
            & $Wix.Source build "1idm.wxs" -arch x64 -d "Version=$Version" -d "SourceDir=$Stage" -o $Msi
            if ($LASTEXITCODE -ne 0) { throw "wix build failed ($LASTEXITCODE)" }
        } finally {
            Pop-Location
        }
        Write-Host "wrote $Msi (unsigned)"
    } else {
        Write-Host "wix not on PATH; skipped MSI"
    }
} finally {
    Remove-Item -Recurse -Force $Stage
}

$Iscc = Get-Command iscc -ErrorAction SilentlyContinue
$DefaultIscc = Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"
if (-not $Iscc -and (Test-Path $DefaultIscc)) {
    $Iscc = Get-Command $DefaultIscc
}
if ($Iscc) {
    & $Iscc.Source "/DMyAppVersion=$Version" (Join-Path $PSScriptRoot "1idm.iss")
    if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed ($LASTEXITCODE)" }
    Write-Host "wrote $(Join-Path $Release '1idm-setup-windows-x64.exe') (unsigned)"
} else {
    Write-Host "iscc not found; skipped Inno Setup installer"
}
