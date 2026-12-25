use std::collections::HashMap;
use std::io::{self, BufReader, BufWriter};
use std::path::PathBuf;
use std::time::Instant;

use clap::{Parser, Subcommand};
use pd_bridge::{
    dispatch_command, load_or_create_token, read_native_frame, start_bridge_server,
    write_native_frame, BridgeCommand, BridgeReply, BridgeState,
};
use pd_core::{
    build_http_client, extract_remote_zip_entry, inspect_remote_zip, lock_named_mutex,
    named_mutex_exists, AppSettings, BrowserProfile, DownloadEngine, DownloadRequest,
    DownloadStatus, EngineConfig, BRIDGE_LAUNCHER_MUTEX, GUI_INSTANCE_MUTEX,
};

#[derive(Parser)]
#[command(
    name = "pdl",
    version,
    about = "PD Manager (Power Download Manager) — High-speed Rust downloader CLI & bridge"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Download a file using multi-connection segmented HTTP/QUIC + .pdpart sparse storage
    Download {
        url: String,
        #[arg(short = 'o', long = "output")]
        output_dir: Option<PathBuf>,
        #[arg(short = 'n', long = "name")]
        filename: Option<String>,
        #[arg(short = 'x', long = "connections", default_value_t = 16)]
        connections: usize,
        #[arg(long = "no-aimd")]
        no_aimd: bool,
        #[arg(long = "verify-sha256")]
        verify_sha256: Option<String>,
        #[arg(long = "limit-mbps")]
        limit_mbps: Option<f64>,
        #[arg(long = "profile", default_value = "chrome")]
        profile: String,
    },
    /// Inspect or extract a file inside a remote ZIP archive using HTTP Range EOCD requests
    InspectZip {
        url: String,
        #[arg(long = "extract")]
        extract_entry: Option<String>,
        #[arg(short = 'o', long = "output")]
        output_file: Option<PathBuf>,
    },
    /// Run headless PD Manager daemon + authenticated 127.0.0.1 HTTP/WebSocket bridge
    Daemon {
        #[arg(long = "port", default_value_t = 17420)]
        port: u16,
        #[arg(short = 'o', long = "output")]
        default_dir: Option<PathBuf>,
    },
    /// Chrome/Edge Native Messaging host (4-byte LE JSON framing on stdin/stdout)
    NativeHost {
        #[arg(long = "port", default_value_t = 17420)]
        port: u16,
    },
    /// Benchmark multi-connection throughput against a target URL (1 vs 4 vs 8 vs 16 conns)
    Bench {
        url: String,
        #[arg(long = "conns", default_value = "1,4,8,16")]
        conns_list: String,
    },
}

fn default_app_data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("PDManager");
    }
    std::env::temp_dir().join("PDManager")
}

fn default_downloads_dir() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return PathBuf::from(profile).join("Downloads");
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn make_engine(limit_bps: Option<u64>) -> pd_core::Result<std::sync::Arc<DownloadEngine>> {
    let data_dir = default_app_data_dir();
    DownloadEngine::open(EngineConfig {
        db_path: data_dir.join("pd-state.sqlite"),
        global_limit_bps: limit_bps,
        ..Default::default()
    })
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let exit_code = match run(cli).await {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    };
    std::process::exit(exit_code);
}

async fn run(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    match cli.command {
        Commands::Download {
            url,
            output_dir,
            filename,
            connections,
            no_aimd,
            verify_sha256,
            limit_mbps,
            profile,
        } => {
            let data_dir = default_app_data_dir();
            let app_settings = AppSettings::load_or_default(&data_dir.join("settings.json"));
            let limit_bps = limit_mbps.map(|m| (m * 1_048_576.0).round() as u64);
            let engine = make_engine(limit_bps)?;
            engine.apply_settings(&app_settings).await;
            let effective_limit = limit_bps.or_else(|| app_settings.global_limit_bps());
            engine.set_bandwidth_limit(effective_limit);
            let save_dir = output_dir.unwrap_or_else(default_downloads_dir);
            let started = Instant::now();

            let snap = engine
                .enqueue(DownloadRequest {
                    url,
                    save_dir,
                    filename,
                    connections,
                    aimd: !no_aimd,
                    expected_sha256: verify_sha256,
                    tls_profile: profile,
                    ..Default::default()
                })
                .await?;

            let mut rx = engine.subscribe();
            let id = snap.id.clone();
            loop {
                if let Some(cur) = engine.get_snapshot(&id).await {
                    if !matches!(
                        cur.status,
                        DownloadStatus::Probing | DownloadStatus::Downloading
                    ) {
                        println!();
                        println!(
                            "Status: {:?} | File: {} | Size: {} B | Time: {:.2}s",
                            cur.status,
                            cur.final_path,
                            cur.downloaded_bytes,
                            started.elapsed().as_secs_f64()
                        );
                        if let Some(sha) = cur.sha256 {
                            println!("SHA-256: {sha}");
                        }
                        if let Some(err) = cur.error_message {
                            return Err(err.into());
                        }
                        break;
                    }
                    let pct = if cur.total_bytes > 0 {
                        (cur.downloaded_bytes as f64 / cur.total_bytes as f64) * 100.0
                    } else {
                        0.0
                    };
                    eprint!(
                        "\r{:<32} {:5.1}% | {:6.2} MB/s | {} conns  ",
                        cur.filename.chars().take(32).collect::<String>(),
                        pct,
                        cur.speed_bps as f64 / 1_048_576.0,
                        cur.connections_active
                    );
                }
                let _ = tokio::time::timeout(std::time::Duration::from_millis(200), rx.recv()).await;
            }
        }

        Commands::InspectZip {
            url,
            extract_entry,
            output_file,
        } => {
            let client = build_http_client(BrowserProfile::Chrome)?;
            let headers = HashMap::new();
            let entries = inspect_remote_zip(&client, &url, &headers).await?;
            println!("Remote ZIP entries ({}):", entries.len());
            for e in &entries {
                println!(
                    "  {:<40} {:>10} B (method {})",
                    e.name, e.uncompressed_size, e.compression_method
                );
            }
            if let Some(target_name) = extract_entry {
                let entry = entries
                    .iter()
                    .find(|e| e.name == target_name)
                    .ok_or_else(|| format!("entry '{target_name}' not found in archive"))?;
                let out = output_file.unwrap_or_else(|| PathBuf::from(&entry.name));
                let written = extract_remote_zip_entry(&client, &url, entry, &out, &headers).await?;
                println!("Extracted '{}' ({written} B) -> {}", entry.name, out.display());
            }
        }

        Commands::Daemon { port, default_dir } => {
            let data_dir = default_app_data_dir();
            let settings_path = data_dir.join("settings.json");
            let app_settings = AppSettings::load_or_default(&settings_path);
            let token = load_or_create_token(&data_dir.join("bridge-token.txt"))?;
            let engine = make_engine(None)?;
            engine.apply_settings(&app_settings).await;
            let save_dir = default_dir.unwrap_or_else(|| PathBuf::from(&app_settings.default_save_dir));
            let mut state = BridgeState::new(engine, token, save_dir);
            state.settings_path = Some(settings_path);
            state.bridge_port = port;
            let (addr, _handle) = start_bridge_server(state, port).await?;
            println!("PD Manager daemon listening on http://{addr}");
            println!("Bridge token saved in {}", data_dir.join("bridge-token.txt").display());
            tokio::signal::ctrl_c().await?;
        }

        Commands::NativeHost { port } => {
            let data_dir = default_app_data_dir();
            let settings_path = data_dir.join("settings.json");
            let app_settings = AppSettings::load_or_default(&settings_path);
            let effective_port = if port != 17420 {
                port
            } else {
                app_settings.bridge_port
            };
            let token = load_or_create_token(&data_dir.join("bridge-token.txt"))?;

            let stdin = io::stdin();
            let stdout = io::stdout();
            let mut reader = BufReader::new(stdin.lock());
            let mut writer = BufWriter::new(stdout.lock());
            let mut local_state: Option<BridgeState> = None;

            while let Some(cmd) = read_native_frame::<_, BridgeCommand>(&mut reader)? {
                match cmd {
                    BridgeCommand::GetBridgeConfig => {
                        let auto_started = ensure_desktop_bridge_running(effective_port).await;
                        let reply = BridgeReply::BridgeConfig {
                            port: effective_port,
                            token: token.clone(),
                            auto_started,
                        };
                        write_native_frame(&mut writer, &reply)?;
                    }
                    other => {
                        if local_state.is_none() {
                            let engine = make_engine(None)?;
                            engine.apply_settings(&app_settings).await;
                            let mut st = BridgeState::new(
                                engine,
                                token.clone(),
                                PathBuf::from(&app_settings.default_save_dir),
                            );
                            st.settings_path = Some(settings_path.clone());
                            st.bridge_port = effective_port;
                            local_state = Some(st);
                        }
                        let reply = dispatch_command(local_state.as_ref().unwrap(), other).await;
                        write_native_frame(&mut writer, &reply)?;
                    }
                }
            }
        }

        Commands::Bench { url, conns_list } => {
            let counts: Vec<usize> = conns_list
                .split(',')
                .filter_map(|s| s.trim().parse::<usize>().ok())
                .filter(|&c| c >= 1 && c <= 32)
                .collect();
            let tmp = std::env::temp_dir().join("pd-bench");
            std::fs::create_dir_all(&tmp)?;
            let engine = DownloadEngine::open(EngineConfig {
                db_path: tmp.join("bench.sqlite"),
                ..Default::default()
            })?;

            println!("PD Manager Local Benchmark ({url}):");
            println!("{:<12} {:<12} {:<14} {}", "Connections", "Time (ms)", "Speed (MB/s)", "SHA-256");
            for conns in counts {
                let name = format!("bench-{conns}.bin");
                let target = tmp.join(&name);
                if target.exists() {
                    let _ = std::fs::remove_file(&target);
                }
                let t0 = Instant::now();
                let snap = engine
                    .enqueue(DownloadRequest {
                        url: url.clone(),
                        save_dir: tmp.clone(),
                        filename: Some(name),
                        connections: conns,
                        aimd: false,
                        ..Default::default()
                    })
                    .await?;
                let done = engine.wait_until_settled(&snap.id).await?;
                let elapsed_ms = t0.elapsed().as_millis().max(1);
                let mbps = (done.downloaded_bytes as f64 / 1_048_576.0)
                    / (elapsed_ms as f64 / 1000.0);
                println!(
                    "{:<12} {:<12} {:<14.2} {}",
                    conns,
                    elapsed_ms,
                    mbps,
                    done.sha256.unwrap_or_else(|| "err".into())
                );
            }
        }
    }
    Ok(())
}

#[cfg(windows)]
fn spawn_detached_background(exe: &std::path::Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, DETACHED_PROCESS,
        PROCESS_INFORMATION, STARTUPINFOW,
    };

    let cmdline_str = format!("\"{}\" --background", exe.display());
    let mut cmdline: Vec<u16> = std::ffi::OsStr::new(&cmdline_str)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let app_wide: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
    si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };

    let ok = unsafe {
        CreateProcessW(
            app_wide.as_ptr(),
            cmdline.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0, // bInheritHandles = FALSE: never inherit Chrome Native Messaging stdout/stderr pipes
            DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW,
            std::ptr::null(),
            std::ptr::null(),
            &si,
            &mut pi,
        )
    };
    if ok != 0 {
        unsafe {
            CloseHandle(pi.hProcess);
            CloseHandle(pi.hThread);
        }
        true
    } else {
        false
    }
}

#[cfg(not(windows))]
fn spawn_detached_background(exe: &std::path::Path) -> bool {
    std::process::Command::new(exe)
        .arg("--background")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .is_ok()
}

fn ensure_desktop_bridge_running_locked(port: u16) -> bool {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let timeout = std::time::Duration::from_millis(150);
    let _launcher_guard = lock_named_mutex(BRIDGE_LAUNCHER_MUTEX, 6000);

    if std::net::TcpStream::connect_timeout(&addr, timeout).is_ok() {
        return false;
    }

    let already_booting = named_mutex_exists(GUI_INSTANCE_MUTEX);
    let mut spawned = false;

    if !already_booting {
        let mut candidates = Vec::new();
        if let Ok(cur) = std::env::current_exe() {
            if let Some(dir) = cur.parent() {
                candidates.push(dir.join("pd-manager.exe"));
            }
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            candidates.push(
                PathBuf::from(local)
                    .join("Programs")
                    .join("PDManager")
                    .join("pd-manager.exe"),
            );
        }

        for exe in candidates {
            if exe.is_file() && spawn_detached_background(&exe) {
                spawned = true;
                break;
            }
        }
        if !spawned {
            return false;
        }
    }

    for _ in 0..50 {
        if std::net::TcpStream::connect_timeout(&addr, timeout).is_ok() {
            return spawned;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    spawned
}

async fn ensure_desktop_bridge_running(port: u16) -> bool {
    if tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .is_ok()
    {
        return false;
    }

    tokio::task::spawn_blocking(move || ensure_desktop_bridge_running_locked(port))
        .await
        .unwrap_or(false)
}
