use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=runtime");
    let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("runtime.o");
    let status = Command::new(env::var_os("RUSTC").unwrap())
        .arg("runtime/lib.rs")
        .args([
            "--crate-name",
            "mini_runtime",
            "--edition=2024",
            "--crate-type=lib",
        ])
        .args(["--emit=obj", "-Cpanic=abort", "-Copt-level=2"])
        .arg("--target")
        .arg(env::var_os("TARGET").unwrap())
        .arg("-o")
        .arg(object)
        .status()
        .expect("could not run rustc for the mini runtime");
    assert!(status.success(), "could not compile the mini runtime");
}
