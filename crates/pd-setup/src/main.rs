#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(embedded_bundle)]
static PD_MANAGER_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pd-manager.exe"));
#[cfg(embedded_bundle)]
static PDL_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pdl.exe"));

#[derive(Debug, Clone, PartialEq, Eq)]
struct CliOptions {
    uninstall: bool,
    silent: bool,
}

fn parse_args<I, S>(args: I) -> CliOptions
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut opts = CliOptions {
        uninstall: false,
        silent: false,
    };
    for a in args {
        let lower = a.as_ref().to_ascii_lowercase();
        if lower == "--uninstall" || lower == "-u" || lower == "/uninstall" {
            opts.uninstall = true;
        } else if lower == "--silent" || lower == "-s" || lower == "/quiet" || lower == "--quiet" {
            opts.silent = true;
        }
    }
    opts
}

fn default_install_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("Programs").join("PDManager");
    }
    std::env::temp_dir().join("PDManager")
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(windows)]
fn ask_yes_no(title: &str, text: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, IDYES, MB_ICONQUESTION, MB_YESNO,
    };
    let t = to_wide_null(title);
    let b = to_wide_null(text);
    let res = unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            b.as_ptr(),
            t.as_ptr(),
            MB_YESNO | MB_ICONQUESTION,
        )
    };
    res == IDYES
}

#[cfg(not(windows))]
fn ask_yes_no(_title: &str, _text: &str) -> bool {
    true
}

#[cfg(windows)]
fn show_info(title: &str, text: &str, is_error: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK,
    };
    let t = to_wide_null(title);
    let b = to_wide_null(text);
    let flags = MB_OK | if is_error { MB_ICONERROR } else { MB_ICONINFORMATION };
    unsafe {
        MessageBoxW(std::ptr::null_mut(), b.as_ptr(), t.as_ptr(), flags);
    }
}

#[cfg(not(windows))]
fn show_info(_title: &str, _text: &str, _is_error: bool) {}

fn ps_quote(s: &str) -> String {
    s.replace('\'', "''")
}

#[cfg(windows)]
fn run_hidden_powershell(script: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to invoke Windows shell helper: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Shell helper exited with {}", out.status)
        } else {
            stderr
        });
    }
    Ok(())
}

#[cfg(not(windows))]
fn run_hidden_powershell(_script: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(not(embedded_bundle))]
fn locate_unbundled_binaries() -> Option<(PathBuf, PathBuf)> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let candidates = [
        dir.to_path_buf(),
        dir.join("target").join("release"),
        dir.parent()?.join("target").join("release"),
        dir.parent()?.parent()?.join("target").join("release"),
    ];
    for c in candidates {
        let gui = c.join("pd-manager.exe");
        let cli = c.join("pdl.exe");
        if gui.is_file() && cli.is_file() {
            return Some((gui, cli));
        }
    }
    None
}

fn deploy_payloads(install_dir: &Path) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    fs::create_dir_all(install_dir)
        .map_err(|e| format!("Could not create '{}': {e}", install_dir.display()))?;

    let dst_gui = install_dir.join("pd-manager.exe");
    let dst_cli = install_dir.join("pdl.exe");
    let dst_uninst = install_dir.join("pd-uninstall.exe");

    #[cfg(embedded_bundle)]
    {
        fs::write(&dst_gui, PD_MANAGER_BYTES)
            .map_err(|e| format!("Failed writing pd-manager.exe: {e}"))?;
        fs::write(&dst_cli, PDL_BYTES)
            .map_err(|e| format!("Failed writing pdl.exe: {e}"))?;
    }

    #[cfg(not(embedded_bundle))]
    {
        let (src_gui, src_cli) = locate_unbundled_binaries().ok_or_else(|| {
            "Setup was built without bundled release binaries and target/release executables were not found."
                .to_string()
        })?;
        fs::copy(&src_gui, &dst_gui).map_err(|e| format!("Failed copying pd-manager.exe: {e}"))?;
        fs::copy(&src_cli, &dst_cli).map_err(|e| format!("Failed copying pdl.exe: {e}"))?;
    }

    if let Ok(self_exe) = std::env::current_exe() {
        if self_exe != dst_uninst {
            let _ = fs::copy(&self_exe, &dst_uninst);
        }
    }

    Ok((dst_gui, dst_cli, dst_uninst))
}

fn run_install(silent: bool) -> Result<(), String> {
    let install_dir = default_install_dir();
    if !silent {
        let proceed = ask_yes_no(
            "PD Manager Setup",
            &format!(
                "Install PD Manager (Power Download Manager) on this PC?\n\nInstall folder:\n{}\n\nIncludes Start Menu & Desktop shortcuts, Windows Search app entry, and CLI tool (pdl).",
                install_dir.display()
            ),
        );
        if !proceed {
            return Ok(());
        }
    }

    // Stop any running instance so binaries can update cleanly.
    let _ = run_hidden_powershell(
        "Get-Process pd-manager -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 250",
    );

    let (dst_gui, dst_cli, dst_uninst) = deploy_payloads(&install_dir)?;

    let q_dir = ps_quote(&install_dir.to_string_lossy());
    let q_gui = ps_quote(&dst_gui.to_string_lossy());
    let q_cli = ps_quote(&dst_cli.to_string_lossy());
    let q_uninst = ps_quote(&dst_uninst.to_string_lossy());

    let register_script = format!(
        r#"
$ErrorActionPreference = 'Stop'
$installDir = '{q_dir}'
$dstGui = '{q_gui}'
$dstCli = '{q_cli}'
$dstUninst = '{q_uninst}'

$userPath = [System.Environment]::GetEnvironmentVariable('Path', 'User')
if (-not $userPath) {{ $userPath = '' }}
$parts = $userPath -split ';' | Where-Object {{ $_ -and ($_.Trim() -ne '') }}
if (-not ($parts | Where-Object {{ $_.TrimEnd('\') -ieq $installDir.TrimEnd('\') }})) {{
  $newPath = (@($parts) + @($installDir)) -join ';'
  [System.Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
}}

$wsh = New-Object -ComObject WScript.Shell
$startMenu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\PD Manager.lnk'
$sc = $wsh.CreateShortcut($startMenu)
$sc.TargetPath = $dstGui
$sc.WorkingDirectory = $installDir
$sc.Description = 'PD Manager (Power Download Manager)'
$sc.IconLocation = "$dstGui,0"
$sc.Save()

$deskDir = [Environment]::GetFolderPath('Desktop')
if ($deskDir -and (Test-Path $deskDir)) {{
  $dsc = $wsh.CreateShortcut((Join-Path $deskDir 'PD Manager.lnk'))
  $dsc.TargetPath = $dstGui
  $dsc.WorkingDirectory = $installDir
  $dsc.Description = 'PD Manager (Power Download Manager)'
  $dsc.IconLocation = "$dstGui,0"
  $dsc.Save()
}}

$appGui = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\pd-manager.exe'
New-Item -Path $appGui -Force | Out-Null
Set-ItemProperty -Path $appGui -Name '(Default)' -Value $dstGui
Set-ItemProperty -Path $appGui -Name 'Path' -Value $installDir

$appCli = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\pdl.exe'
New-Item -Path $appCli -Force | Out-Null
Set-ItemProperty -Path $appCli -Name '(Default)' -Value $dstCli
Set-ItemProperty -Path $appCli -Name 'Path' -Value $installDir

$uninstCmd = if (Test-Path $dstUninst) {{ "`"$dstUninst`" --uninstall" }} else {{ "`"$dstGui`"" }}
$uk = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PDManager'
New-Item -Path $uk -Force | Out-Null
Set-ItemProperty -Path $uk -Name 'DisplayName' -Value 'PD Manager'
Set-ItemProperty -Path $uk -Name 'DisplayVersion' -Value '0.1.0'
Set-ItemProperty -Path $uk -Name 'Publisher' -Value 'PD Manager'
Set-ItemProperty -Path $uk -Name 'DisplayIcon' -Value "$dstGui,0"
Set-ItemProperty -Path $uk -Name 'InstallLocation' -Value $installDir
Set-ItemProperty -Path $uk -Name 'UninstallString' -Value $uninstCmd
Set-ItemProperty -Path $uk -Name 'NoModify' -Value 1 -Type DWord
Set-ItemProperty -Path $uk -Name 'NoRepair' -Value 1 -Type DWord

$pdDataDir = Join-Path $env:LOCALAPPDATA 'PDManager'
New-Item -ItemType Directory -Force -Path $pdDataDir | Out-Null
$nativeHostWrapper = Join-Path $pdDataDir 'pd-native-host.cmd'
$nativeHostManifest = Join-Path $pdDataDir 'com.pdmanager.host.json'
[System.IO.File]::WriteAllText($nativeHostWrapper, "@echo off`r`n`"$dstCli`" native-host`r`n", [System.Text.Encoding]::ASCII)
$manifestJson = @{{
  name = 'com.pdmanager.host'
  description = 'PD Manager (Power Download Manager) Native Messaging Host'
  path = $nativeHostWrapper
  type = 'stdio'
  allowed_origins = @('chrome-extension://gokhamgolipidcjmggfhehdmajhcdcad/')
}} | ConvertTo-Json -Depth 4
[System.IO.File]::WriteAllText($nativeHostManifest, $manifestJson, (New-Object System.Text.UTF8Encoding($false)))
foreach ($nmKey in @(
  'HKCU:\Software\Google\Chrome\NativeMessagingHosts\com.pdmanager.host',
  'HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\com.pdmanager.host'
)) {{
  New-Item -Path $nmKey -Force | Out-Null
  Set-ItemProperty -Path $nmKey -Name '(Default)' -Value $nativeHostManifest
}}

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class PdShellRefresh {{
    [DllImport("shell32.dll")]
    public static extern void SHChangeNotify(int wEventId, uint uFlags, IntPtr dwItem1, IntPtr dwItem2);
}}
"@ -ErrorAction SilentlyContinue
[PdShellRefresh]::SHChangeNotify(0x08000000, 0x0000, [IntPtr]::Zero, [IntPtr]::Zero)
"#
    );

    run_hidden_powershell(&register_script)?;

    if !silent {
        let launch_now = ask_yes_no(
            "PD Manager Installed",
            "PD Manager was installed successfully!\n\nYou can search 'PD Manager' anytime in Windows Search or double-click the Desktop shortcut.\n\nLaunch PD Manager now?",
        );
        if launch_now {
            let _ = Command::new(&dst_gui).current_dir(&install_dir).spawn();
        }
    }

    Ok(())
}

fn run_uninstall(silent: bool) -> Result<(), String> {
    let install_dir = default_install_dir();
    if !silent {
        let proceed = ask_yes_no(
            "Uninstall PD Manager",
            "Remove PD Manager from Start Menu, Desktop, Windows Search, and PATH?\n\n(Your downloaded files in Downloads will remain safe.)",
        );
        if !proceed {
            return Ok(());
        }
    }

    let q_dir = ps_quote(&install_dir.to_string_lossy());
    let script = format!(
        r#"
Get-Process pd-manager -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 250

$installDir = '{q_dir}'
foreach ($sc in @(
  (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\PD Manager.lnk'),
  (Join-Path ([Environment]::GetFolderPath('Desktop')) 'PD Manager.lnk')
)) {{
  if ($sc -and (Test-Path $sc)) {{ Remove-Item -Path $sc -Force -ErrorAction SilentlyContinue }}
}}

foreach ($reg in @(
  'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\pd-manager.exe',
  'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\pdl.exe',
  'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PDManager',
  'HKCU:\Software\Google\Chrome\NativeMessagingHosts\com.pdmanager.host',
  'HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\com.pdmanager.host'
)) {{
  if (Test-Path $reg) {{ Remove-Item -Path $reg -Recurse -Force -ErrorAction SilentlyContinue }}
}}

$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
if (Test-Path $runKey) {{
  Remove-ItemProperty -Path $runKey -Name 'PDManager' -ErrorAction SilentlyContinue
}}

$userPath = [System.Environment]::GetEnvironmentVariable('Path', 'User')
if ($userPath) {{
  $filtered = ($userPath -split ';' | Where-Object {{ $_ -and ($_.TrimEnd('\') -ine $installDir.TrimEnd('\')) }}) -join ';'
  [System.Environment]::SetEnvironmentVariable('Path', $filtered, 'User')
}}

if (Test-Path $installDir) {{
  Get-ChildItem $installDir -Force | Where-Object {{ $_.Name -ne 'pd-uninstall.exe' }} | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
}}
"#
    );

    run_hidden_powershell(&script)?;

    // Schedule silent cleanup of install directory after pd-uninstall.exe exits
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let cmd = format!(
            "ping -n 2 127.0.0.1 >nul & rmdir /s /q \"{}\"",
            install_dir.display()
        );
        let _ = Command::new("cmd.exe")
            .args(["/c", &cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    if !silent {
        show_info(
            "PD Manager Uninstalled",
            "PD Manager has been removed cleanly.",
            false,
        );
    }

    Ok(())
}

fn main() {
    let opts = parse_args(std::env::args().skip(1));
    let res = if opts.uninstall {
        run_uninstall(opts.silent)
    } else {
        run_install(opts.silent)
    };

    if let Err(err) = res {
        if !opts.silent {
            show_info("PD Manager Setup Error", &err, true);
        } else {
            eprintln!("error: {err}");
        }
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_install_and_uninstall_flags() {
        assert_eq!(
            parse_args::<[&str; 0], &str>([]),
            CliOptions {
                uninstall: false,
                silent: false,
            }
        );
        assert_eq!(
            parse_args(["--uninstall", "--silent"]),
            CliOptions {
                uninstall: true,
                silent: true,
            }
        );
        assert_eq!(ps_quote("C:\\Bob's Apps"), "C:\\Bob''s Apps");
    }
}
