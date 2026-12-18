param(
  [string]$ExtensionId = "gokhamgolipidcjmggfhehdmajhcdcad",
  [string]$PdlExePath = ""
)

$ErrorActionPreference = "Stop"
if ([string]::IsNullOrWhiteSpace($PdlExePath)) {
  $installedPdl = Join-Path $env:LOCALAPPDATA "Programs\PDManager\pdl.exe"
  if (Test-Path $installedPdl) {
    $PdlExePath = $installedPdl
  } else {
    $PdlExePath = Join-Path (Split-Path $PSScriptRoot -Parent) "..\target\release\pdl.exe"
  }
}
$resolvedExe = (Resolve-Path $PdlExePath).Path
$appDataDir = Join-Path $env:LOCALAPPDATA "PDManager"
New-Item -ItemType Directory -Force -Path $appDataDir | Out-Null

$manifestPath = Join-Path $appDataDir "com.pdmanager.host.json"
$wrapperBat = Join-Path $appDataDir "pd-native-host.cmd"

"@echo off`r`n`"$resolvedExe`" native-host`r`n" | Set-Content -Path $wrapperBat -Encoding Ascii

$origins = @("chrome-extension://$ExtensionId/", "chrome-extension://gokhamgolipidcjmggfhehdmajhcdcad/") | Select-Object -Unique
$manifest = @{
  name = "com.pdmanager.host"
  description = "PD Manager (Power Download Manager) Native Messaging Host"
  path = $wrapperBat
  type = "stdio"
  allowed_origins = @($origins)
} | ConvertTo-Json -Depth 4

[System.IO.File]::WriteAllText($manifestPath, $manifest, (New-Object System.Text.UTF8Encoding($false)))

foreach ($regPath in @(
  "HKCU:\Software\Google\Chrome\NativeMessagingHosts\com.pdmanager.host",
  "HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\com.pdmanager.host"
)) {
  New-Item -Path $regPath -Force | Out-Null
  Set-ItemProperty -Path $regPath -Name "(Default)" -Value $manifestPath
}

Write-Output "Registered com.pdmanager.host -> $manifestPath (Extension ID: $ExtensionId)"
