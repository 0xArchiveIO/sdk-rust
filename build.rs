use std::{env, process::Command};

// Rust has no runtime version API. Record the compiler used for this build.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let output = Command::new(env::var_os("RUSTC").expect("Cargo sets RUSTC"))
        .arg("--version")
        .output()
        .expect("read rustc version");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let version = stdout.split_whitespace().nth(1).unwrap_or("unknown");
    println!("cargo:rustc-env=OXARCHIVE_RUSTC_VERSION={version}");
}
