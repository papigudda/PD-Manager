param(
  [switch]$NoDesktopShortcut
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path $PSScriptRoot -Parent
$releaseDir = Join-Path $repoRoot "target\release"
$srcGui = Join-Path $releaseDir "pd-manager.exe"
$srcCli = Join-Path $releaseDir "pdl.exe"

if (-not (Test-Path $srcGui)) {
  throw "Missing '$srcGui'. Run: cargo build --release --bin pdl --bin pd-manager"
}

$installDir = Join-Path $env:LOCALAPPDATA "Programs\PDManager"
New-Item -ItemType Directory -Force -Path $installDir | Out-Null

$dstGui = Join-Path $installDir "pd-manager.exe"
$dstCli = Join-Path $installDir "pdl.exe"
$dstUninstall = Join-Path $installDir "uninstall-windows.ps1"

# Stop running app if upgrading in-place
Get-Process pd-manager -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 200

Copy-Item -Path $srcGui -Destination $dstGui -Force
if (Test-Path $srcCli) {
  Copy-Item -Path $srcCli -Destination $dstCli -Force
}
Copy-Item -Path (Join-Path $PSScriptRoot "uninstall-windows.ps1") -Destination $dstUninstall -Force

# Add install directory to user PATH (idempotent) for `pdl` CLI
$userPath = [System.Environment]::GetEnvironmentVariable("Path", "User")
if (-not $userPath) { $userPath = "" }
$parts = $userPath -split ";" | Where-Object { $_ -and ($_.Trim() -ne "") }
if (-not ($parts | Where-Object { $_.TrimEnd('\') -ieq $installDir.TrimEnd('\') })) {
  $newPath = (@($parts) + @($installDir)) -join ";"
  [System.Environment]::SetEnvironmentVariable("Path", $newPath, "User")
}

# Register Start Menu & optional Desktop shortcuts (.lnk) so Windows Search lists "PD Manager" (App)
$wsh = New-Object -ComObject WScript.Shell
$startMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$startShortcutPath = Join-Path $startMenuDir "PD Manager.lnk"

$sc = $wsh.CreateShortcut($startShortcutPath)
$sc.TargetPath = $dstGui
$sc.WorkingDirectory = $installDir
$sc.Description = "PD Manager (Power Download Manager)"
$sc.IconLocation = "$dstGui,0"
$sc.Save()

if (-not $NoDesktopShortcut) {
  $desktopDir = [Environment]::GetFolderPath("Desktop")
  if ($desktopDir -and (Test-Path $desktopDir)) {
    $deskShortcutPath = Join-Path $desktopDir "PD Manager.lnk"
    $dsc = $wsh.CreateShortcut($deskShortcutPath)
    $dsc.TargetPath = $dstGui
    $dsc.WorkingDirectory = $installDir
    $dsc.Description = "PD Manager (Power Download Manager)"
    $dsc.IconLocation = "$dstGui,0"
    $dsc.Save()
  }
}

# Register HKCU App Paths & Installed Apps (Uninstall) entry
$appPathsGui = "HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\pd-manager.exe"
New-Item -Path $appPathsGui -Force | Out-Null
Set-ItemProperty -Path $appPathsGui -Name "(Default)" -Value $dstGui
Set-ItemProperty -Path $appPathsGui -Name "Path" -Value $installDir

if (Test-Path $dstCli) {
  $appPathsCli = "HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\pdl.exe"
  New-Item -Path $appPathsCli -Force | Out-Null
  Set-ItemProperty -Path $appPathsCli -Name "(Default)" -Value $dstCli
  Set-ItemProperty -Path $appPathsCli -Name "Path" -Value $installDir

  $pdDataDir = Join-Path $env:LOCALAPPDATA "PDManager"
  New-Item -ItemType Directory -Force -Path $pdDataDir | Out-Null
  $nativeHostWrapper = Join-Path $pdDataDir "pd-native-host.cmd"
  $nativeHostManifest = Join-Path $pdDataDir "com.pdmanager.host.json"
  [System.IO.File]::WriteAllText($nativeHostWrapper, "@echo off`r`n`"$dstCli`" native-host`r`n", [System.Text.Encoding]::ASCII)
  $manifestJson = @{
    name = "com.pdmanager.host"
    description = "PD Manager (Power Download Manager) Native Messaging Host"
    path = $nativeHostWrapper
    type = "stdio"
    allowed_origins = @("chrome-extension://gokhamgolipidcjmggfhehdmajhcdcad/")
  } | ConvertTo-Json -Depth 4
  [System.IO.File]::WriteAllText($nativeHostManifest, $manifestJson, (New-Object System.Text.UTF8Encoding($false)))

  foreach ($nmKey in @(
    "HKCU:\Software\Google\Chrome\NativeMessagingHosts\com.pdmanager.host",
    "HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\com.pdmanager.host"
  )) {
    New-Item -Path $nmKey -Force | Out-Null
    Set-ItemProperty -Path $nmKey -Name "(Default)" -Value $nativeHostManifest
  }
}

$uninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PDManager"
New-Item -Path $uninstallKey -Force | Out-Null
Set-ItemProperty -Path $uninstallKey -Name "DisplayName" -Value "PD Manager"
Set-ItemProperty -Path $uninstallKey -Name "DisplayVersion" -Value "0.1.0"
Set-ItemProperty -Path $uninstallKey -Name "Publisher" -Value "PD Manager"
Set-ItemProperty -Path $uninstallKey -Name "DisplayIcon" -Value "$dstGui,0"
Set-ItemProperty -Path $uninstallKey -Name "InstallLocation" -Value $installDir
Set-ItemProperty -Path $uninstallKey -Name "UninstallString" -Value "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$dstUninstall`""
Set-ItemProperty -Path $uninstallKey -Name "NoModify" -Value 1 -Type DWord
Set-ItemProperty -Path $uninstallKey -Name "NoRepair" -Value 1 -Type DWord

# Notify Windows Shell so icons & Start Menu entries refresh immediately
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class PdShellNotify {
    [DllImport("shell32.dll")]
    public static extern void SHChangeNotify(int wEventId, uint uFlags, IntPtr dwItem1, IntPtr dwItem2);
}
"@ -ErrorAction SilentlyContinue
[PdShellNotify]::SHChangeNotify(0x08000000, 0x0000, [IntPtr]::Zero, [IntPtr]::Zero)

Write-Output "Installed PD Manager -> $dstGui"
Write-Output "Start Menu shortcut  -> $startShortcutPath"
