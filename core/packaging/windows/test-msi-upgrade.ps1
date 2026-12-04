# Release smoke test: the RIDE MSI upgrades an existing 1nternet Downloader (1IDM) MSI
# install in place, keeps the user's data, and refuses a downgrade. Run as administrator
# on a disposable Windows machine or CI runner: it installs and removes per-machine MSIs.
#
#   powershell -File core/packaging/windows/test-msi-upgrade.ps1 `
#       -OldMsi 1idm-windows-x64.msi -NewMsi ride-windows-x64.msi [-SameVersionMsi ride-0.1.0.msi]
#
# -OldMsi          the released 1IDM MSI (v0.1.0: gh release download v0.1.0 -p 1idm-windows-x64.msi)
# -NewMsi          the RIDE MSI to release
# -SameVersionMsi  optional: a RIDE MSI built with the old version number (0.1.0), to check
#                  that a same-version rebrand still replaces 1IDM (AllowSameVersionUpgrades)
#
# User data goes to a scratch APPDATA (never the real one). Installer logs are written
# to -LogDir. Exits non-zero on the first failed check.
param(
    [Parameter(Mandatory)] [string]$OldMsi,
    [Parameter(Mandatory)] [string]$NewMsi,
    [string]$SameVersionMsi = "",
    [string]$LogDir = (Join-Path $env:TEMP "ride-msi-upgrade-logs")
)
$ErrorActionPreference = "Stop"

# Shared by 1IDM and RIDE; changing it would install RIDE next to 1IDM instead of over it.
$UpgradeCode = "{6B1E4C2D-8A57-4F0B-9D3E-2C71A9F05B14}"
$OldExe = Join-Path $env:ProgramFiles "1nternet Downloader\1idm.exe"
$NewExe = Join-Path $env:ProgramFiles "RIDE\ride.exe"
$StartMenu = Join-Path $env:ProgramData "Microsoft\Windows\Start Menu\Programs"
$Marker = "C:\ride-upgrade-marker"

$OldMsi = (Resolve-Path $OldMsi).Path
$NewMsi = (Resolve-Path $NewMsi).Path
if ($SameVersionMsi) { $SameVersionMsi = (Resolve-Path $SameVersionMsi).Path }
New-Item -ItemType Directory -Force -Path $LogDir | Out-Null

# Scratch user data: the apps read APPDATA first, and child processes inherit it.
$env:APPDATA = Join-Path $env:TEMP ("ride-upgrade-appdata-" + [guid]::NewGuid().ToString("n"))
New-Item -ItemType Directory -Path $env:APPDATA | Out-Null
$DataDir = Join-Path $env:APPDATA "InternetDownloader"

$script:failures = 0
# $ok may arrive as an array when a function also wrote to the pipeline: its last value
# is the result.
function Test-True($ok) { [bool](@($ok) | Select-Object -Last 1) }
function Check($ok, [string]$what) {
    if (Test-True $ok) { Write-Host "PASS  $what" } else { Write-Host "FAIL  $what"; $script:failures++ }
}
function Require($ok, [string]$what) {
    Check $ok $what
    if (-not (Test-True $ok)) { throw "stopping: $what" }
}

$Installer = New-Object -ComObject WindowsInstaller.Installer
function Get-Products {
    @($Installer.RelatedProducts($UpgradeCode)) | Where-Object { $_ } | ForEach-Object {
        [pscustomobject]@{
            Code    = $_
            Name    = $Installer.ProductInfo($_, "ProductName")
            Version = $Installer.ProductInfo($_, "VersionString")
        }
    }
}
function Get-MsiProperty([string]$Msi, [string]$Name) {
    $db = $Installer.GetType().InvokeMember("OpenDatabase", "InvokeMethod", $null, $Installer, @($Msi, 0))
    $view = $db.GetType().InvokeMember("OpenView", "InvokeMethod", $null, $db, @("SELECT Value FROM Property WHERE Property = '$Name'"))
    $view.GetType().InvokeMember("Execute", "InvokeMethod", $null, $view, $null) | Out-Null
    $rec = $view.GetType().InvokeMember("Fetch", "InvokeMethod", $null, $view, $null)
    $value = if ($rec) { $rec.GetType().InvokeMember("StringData", "GetProperty", $null, $rec, 1) } else { $null }
    $view.GetType().InvokeMember("Close", "InvokeMethod", $null, $view, $null) | Out-Null
    return $value
}
function Invoke-Msi([string]$Verb, [string]$Msi, [string]$Log) {
    $logPath = Join-Path $LogDir $Log
    $p = Start-Process msiexec.exe -ArgumentList "$Verb `"$Msi`" /qn /norestart /l*v `"$logPath`"" -Wait -PassThru
    Write-Host "msiexec $Verb $(Split-Path -Leaf $Msi): exit $($p.ExitCode) (log: $logPath)"
    return $p.ExitCode
}
function Get-IdrCommand {
    (Get-ItemProperty -Path "HKCU:\Software\Classes\idr\shell\open\command" -ErrorAction SilentlyContinue).'(default)'
}
# Starts the app, waits until $Until is true (it registers idr:// and opens its database
# before showing a window), then closes it.
function Invoke-AppUntil([string]$Exe, [scriptblock]$Until, [int]$Seconds = 90) {
    $p = Start-Process -FilePath $Exe -PassThru
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline -and -not (& $Until)) { Start-Sleep -Milliseconds 500 }
    $ok = [bool](& $Until)
    Start-Sleep -Seconds 2   # let it finish writing settings and the database
    if (-not $ok) {
        # What the app did, to tell "didn't start" from "started but wrote elsewhere".
        $state = if ($p.HasExited) { "exited with code $($p.ExitCode)" } else { "still running" }
        Write-Host "  diagnostics: $(Split-Path -Leaf $Exe) $state; idr:// command = '$(Get-IdrCommand)'"
        Write-Host "  data folder $DataDir : $((Get-ChildItem $DataDir -Name -ErrorAction SilentlyContinue) -join ', ')"
        $log = Join-Path $DataDir "logs\idr.log"
        if (Test-Path $log) { Get-Content $log -Tail 15 | ForEach-Object { Write-Host "  log: $_" } }
    }
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
    Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($Exe)) -ErrorAction SilentlyContinue | Stop-Process -Force
    return $ok
}
function Remove-All {
    foreach ($p in Get-Products) {
        Start-Process msiexec.exe -ArgumentList "/x $($p.Code) /qn /norestart" -Wait | Out-Null
    }
}

$startedClean = $false
try {
    # Never touch an existing install: the cleanup below only runs after a clean start.
    Require (@(Get-Products).Count -eq 0) "no 1IDM/RIDE product is installed before the test"
    $startedClean = $true

    $newUpgradeCode = Get-MsiProperty $NewMsi "UpgradeCode"
    $oldUpgradeCode = Get-MsiProperty $OldMsi "UpgradeCode"
    Require ($newUpgradeCode -eq $UpgradeCode) "RIDE MSI keeps UpgradeCode $UpgradeCode (found $newUpgradeCode)"
    Require ($oldUpgradeCode -eq $UpgradeCode) "1IDM MSI has UpgradeCode $UpgradeCode (found $oldUpgradeCode)"
    $newVersion = Get-MsiProperty $NewMsi "ProductVersion"
    $oldVersion = Get-MsiProperty $OldMsi "ProductVersion"
    Write-Host "1IDM MSI $oldVersion, RIDE MSI $newVersion"

    # Each scenario: install 1IDM and use it, then install RIDE over it.
    $scenarios = @(@{ Name = "upgrade"; Msi = $NewMsi; Version = $newVersion })
    if ($SameVersionMsi) {
        $scenarios = @(@{ Name = "same-version"; Msi = $SameVersionMsi; Version = (Get-MsiProperty $SameVersionMsi "ProductVersion") }) + $scenarios
    }

    foreach ($s in $scenarios) {
        Write-Host "`n=== 1IDM $oldVersion -> RIDE $($s.Version) ($($s.Name)) ==="
        Remove-Item -Recurse -Force $DataDir -ErrorAction SilentlyContinue
        Remove-Item -Recurse -Force "HKCU:\Software\Classes\idr" -ErrorAction SilentlyContinue

        Require ((Invoke-Msi "/i" $OldMsi "$($s.Name)-1-install-1idm.log") -eq 0) "1IDM MSI installs"
        $p = @(Get-Products)
        Require ($p.Count -eq 1 -and $p[0].Name -eq "1nternet Downloader") "one product registered: 1nternet Downloader"
        Require (Test-Path $OldExe) "1idm.exe installed at $OldExe"

        # Use 1IDM once: it creates its data folder and registers idr://.
        $seeded = Invoke-AppUntil $OldExe { (Test-Path (Join-Path $DataDir "downloads.db")) -and ((Get-IdrCommand) -like "*1idm.exe*") }
        if (Test-True $seeded) {
            Write-Host "PASS  1IDM created downloads.db and registered idr:// for 1idm.exe"
        } else {
            # The released 1IDM 0.1.0 package lacks runtime DLLs on some machines (fixed
            # in later packages), so it may not start. That's a fault of the old package,
            # not of the upgrade: carry on with 1IDM's data and idr:// recreated below.
            Write-Host "NOTE  1IDM $oldVersion didn't start here; recreating its idr:// entry and data instead"
            Write-Host "      installed files: $((Get-ChildItem (Split-Path $OldExe) -Name) -join ', ')"
        }
        if (-not ((Get-IdrCommand) -like "*1idm.exe*")) {
            # Recreate what 1IDM registers, so the migration below is still exercised.
            New-Item -Force -Path "HKCU:\Software\Classes\idr\shell\open\command" -Value "`"$OldExe`" `"%1`"" | Out-Null
            Set-ItemProperty -Path "HKCU:\Software\Classes\idr" -Name "(default)" -Value "URL:1nternet Downloader Protocol"
        }
        # User data to look for after the upgrade.
        New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
        $settingsPath = Join-Path $DataDir "settings.json"
        $settings = if (Test-Path $settingsPath) { Get-Content $settingsPath -Raw | ConvertFrom-Json } else { [pscustomobject]@{} }
        $settings | Add-Member -Force -NotePropertyName downloadDir -NotePropertyValue $Marker
        $settings | ConvertTo-Json -Depth 20 | Set-Content -Encoding UTF8 $settingsPath
        Set-Content -Path (Join-Path $DataDir "upgrade-marker.txt") -Value "kept"
        $dbBefore = if (Test-Path (Join-Path $DataDir "downloads.db")) { (Get-Item (Join-Path $DataDir "downloads.db")).Length } else { 0 }

        Require ((Invoke-Msi "/i" $s.Msi "$($s.Name)-2-install-ride.log") -eq 0) "RIDE MSI installs over 1IDM"
        $p = @(Get-Products)
        Check ($p.Count -eq 1) "exactly one product registered after the upgrade (found $($p.Count): $(($p | ForEach-Object { "$($_.Name) $($_.Version)" }) -join ', '))"
        Check ($p.Count -ge 1 -and $p[0].Name -eq "RIDE" -and $p[0].Version -eq $s.Version) "registered product is RIDE $($s.Version)"
        Check (-not (Test-Path $OldExe)) "1idm.exe removed"
        Check (Test-Path $NewExe) "ride.exe installed at $NewExe"
        Check (Test-Path (Join-Path $StartMenu "RIDE.lnk")) "Start menu shortcut RIDE.lnk"
        Check (-not (Test-Path (Join-Path $StartMenu "1nternet Downloader.lnk"))) "old Start menu shortcut removed"

        $infoFile = Join-Path $LogDir "build-info.txt"
        Start-Process -FilePath $NewExe -ArgumentList "--build-info" -RedirectStandardOutput $infoFile -NoNewWindow -Wait
        $info = [string](Get-Content $infoFile -Raw -ErrorAction SilentlyContinue)
        Check ($info -match "(?m)^torrent=yes") "ride.exe --build-info reports torrent=yes"

        # The data folder name is unchanged, so RIDE opens 1IDM's data as is.
        Check (Test-Path (Join-Path $DataDir "upgrade-marker.txt")) "user data folder survives the upgrade"
        $migrated = Invoke-AppUntil $NewExe { (Get-IdrCommand) -like "*RIDE\ride.exe*" }
        Check $migrated "first RIDE start re-registers idr:// for ride.exe (was: 1idm.exe)"
        Check ((Get-IdrCommand) -notlike "*1idm.exe*") "idr:// no longer points at the removed 1idm.exe"
        Check ((Get-Content $settingsPath -Raw) -like "*ride-upgrade-marker*") "settings.json kept (download folder setting unchanged)"
        $db = Join-Path $DataDir "downloads.db"
        Check ((Test-Path $db) -and (Get-Item $db).Length -ge $dbBefore) "downloads.db kept ($dbBefore -> $(if (Test-Path $db) { (Get-Item $db).Length } else { 'missing' }) bytes)"

        if ($s.Name -eq "upgrade") {
            Write-Host "`n=== downgrade: 1IDM $oldVersion over RIDE $($s.Version) ==="
            $code = Invoke-Msi "/i" $OldMsi "downgrade-1idm-over-ride.log"
            Check ($code -ne 0) "installing the older 1IDM MSI over RIDE is refused (exit $code)"
            $p = @(Get-Products)
            Check ($p.Count -eq 1 -and $p[0].Name -eq "RIDE") "RIDE is still the only registered product"
            Check (Test-Path $NewExe) "ride.exe still installed"
        }

        Require ((Invoke-Msi "/x" $s.Msi "$($s.Name)-3-uninstall-ride.log") -eq 0) "RIDE uninstalls"
        Check (@(Get-Products).Count -eq 0) "nothing registered after uninstall"
        Check (Test-Path (Join-Path $DataDir "upgrade-marker.txt")) "uninstall leaves user data alone"
    }

    Write-Host "`n=== clean RIDE install ==="
    Remove-Item -Recurse -Force $DataDir -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force "HKCU:\Software\Classes\idr" -ErrorAction SilentlyContinue
    Require ((Invoke-Msi "/i" $NewMsi "clean-1-install-ride.log") -eq 0) "RIDE MSI installs on a clean machine"
    $p = @(Get-Products)
    Check ($p.Count -eq 1 -and $p[0].Name -eq "RIDE" -and $p[0].Version -eq $newVersion) "one product registered: RIDE $newVersion"
    Check (Test-Path $NewExe) "ride.exe installed"
    Check (Invoke-AppUntil $NewExe { ((Get-IdrCommand) -like "*RIDE\ride.exe*") -and (Test-Path (Join-Path $DataDir "downloads.db")) }) "first start registers idr:// and creates its data folder"
    Check ((Invoke-Msi "/x" $NewMsi "clean-2-uninstall-ride.log") -eq 0) "RIDE uninstalls"
} finally {
    if ($startedClean) { Remove-All }
    Remove-Item -Recurse -Force $env:APPDATA -ErrorAction SilentlyContinue
}

if ($script:failures -gt 0) {
    Write-Host "`n$($script:failures) check(s) failed"
    exit 1
}
Write-Host "`nAll MSI upgrade checks passed"
