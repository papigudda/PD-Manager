$ErrorActionPreference = "Stop"

$installDir = Join-Path $env:LOCALAPPDATA "Programs\PDManager"
Get-Process pd-manager -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 200

foreach ($sc in @(
  (Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\PD Manager.lnk"),
  (Join-Path ([Environment]::GetFolderPath("Desktop")) "PD Manager.lnk")
)) {
  if ($sc -and (Test-Path $sc)) {
    Remove-Item -Path $sc -Force -ErrorAction SilentlyContinue
  }
}

foreach ($reg in @(
  "HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\pd-manager.exe",
  "HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\pdl.exe",
  "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PDManager",
  "HKCU:\Software\Google\Chrome\NativeMessagingHosts\com.pdmanager.host",
  "HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\com.pdmanager.host"
)) {
  if (Test-Path $reg) {
    Remove-Item -Path $reg -Recurse -Force -ErrorAction SilentlyContinue
  }
}

$userPath = [System.Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath) {
  $filtered = ($userPath -split ";" | Where-Object { $_ -and ($_.TrimEnd('\') -ine $installDir.TrimEnd('\')) }) -join ";"
  [System.Environment]::SetEnvironmentVariable("Path", $filtered, "User")
}

if (Test-Path $installDir) {
  Remove-Item -Path $installDir -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Output "Uninstalled PD Manager cleanly."
