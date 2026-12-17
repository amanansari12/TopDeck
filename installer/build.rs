use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(out) = Command::new("rc.exe").arg("/?").output() {
        if out.status.success() || !out.stdout.is_empty() || !out.stderr.is_empty() {
            return Some(PathBuf::from("rc.exe"));
        }
    }
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits) {
        let mut candidates: Vec<PathBuf> = entries
            .flatten()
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
    println!("cargo:rerun-if-changed=setup.rc");
    println!("cargo:rerun-if-changed=../assets/topdeck.ico");
    println!("cargo:rerun-if-changed=../assets/topdeck.manifest");
    println!("cargo:rerun-if-changed=../target/release/topdeck.exe");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let rc_file = Path::new("setup.rc");
    let Some(rc_exe) = find_rc_exe() else {
        return;
    };

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let out_res = out_dir.join("setup.res");
    let status = Command::new(&rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&out_res)
        .arg(rc_file)
        .status();

    if matches!(status, Ok(s) if s.success()) && out_res.is_file() {
        println!("cargo:rustc-link-arg-bins={}", out_res.display());
    }
}
