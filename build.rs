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
    println!("cargo:rerun-if-changed=assets/topdeck.rc");
    println!("cargo:rerun-if-changed=assets/topdeck.ico");
    println!("cargo:rerun-if-changed=assets/topdeck.manifest");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let rc_file = Path::new("assets/topdeck.rc");
    if !rc_file.is_file() {
        return;
    }

    let Some(rc_exe) = find_rc_exe() else {
        println!("cargo:warning=rc.exe not found; skipping Windows icon and manifest embedding");
        return;
    };

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let out_res = out_dir.join("topdeck.res");
    let status = Command::new(&rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&out_res)
        .arg(rc_file)
        .status();

    match status {
        Ok(s) if s.success() && out_res.is_file() => {
            println!("cargo:rustc-link-arg-bins={}", out_res.display());
        }
        Ok(s) => {
            println!("cargo:warning=rc.exe exited with {s}; skipping Windows resource link");
        }
        Err(e) => {
            println!("cargo:warning=failed to run rc.exe: {e}");
        }
    }
}
