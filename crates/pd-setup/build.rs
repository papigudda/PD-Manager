use std::path::PathBuf;
use std::process::Command;

fn find_windows_rc() -> Option<PathBuf> {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    let kits_bin = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(&kits_bin) {
        let mut candidates: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        candidates.sort();
        if let Some(latest) = candidates.pop() {
            return Some(latest);
        }
    }
    None
}

fn main() {
    println!("cargo:rustc-check-cfg=cfg(embedded_bundle)");
    println!("cargo:rerun-if-env-changed=PD_SETUP_BUNDLE_DIR");
    println!("cargo:rerun-if-changed=assets/setup.rc");
    println!("cargo:rerun-if-changed=../pd-gui/assets/pd-logo.ico");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    if let Some(bundle_dir) = std::env::var_os("PD_SETUP_BUNDLE_DIR") {
        let dir = PathBuf::from(bundle_dir);
        let src_gui = dir.join("pd-manager.exe");
        let src_cli = dir.join("pdl.exe");
        if src_gui.is_file() && src_cli.is_file() {
            let dst_gui = out_dir.join("pd-manager.exe");
            let dst_cli = out_dir.join("pdl.exe");
            std::fs::copy(&src_gui, &dst_gui).expect("copy pd-manager.exe for setup bundle");
            std::fs::copy(&src_cli, &dst_cli).expect("copy pdl.exe for setup bundle");
            println!("cargo:rerun-if-changed={}", src_gui.display());
            println!("cargo:rerun-if-changed={}", src_cli.display());
            println!("cargo:rustc-cfg=embedded_bundle");
        }
    }

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let Some(rc_exe) = find_windows_rc() else {
        println!("cargo:warning=rc.exe not found; skipping Setup icon/version embed");
        return;
    };

    let res_path = out_dir.join("pd_setup.res");
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("MANIFEST_DIR"));
    let rc_path = manifest_dir.join("assets").join("setup.rc");

    let status = Command::new(rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&res_path)
        .arg(&rc_path)
        .status();

    if let Ok(st) = status {
        if st.success() {
            println!("cargo:rustc-link-arg-bins={}", res_path.display());
        }
    }
}
