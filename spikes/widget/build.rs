//! Compiles the few lines of Swift that the app needs and links them into it. The widgets are a
//! program of their own, which build.sh makes. The Command Line Tools are enough for both.

use std::path::Path;
use std::process::Command;

fn output(command: &mut Command) -> String {
    let done = command.output().expect("could not run a command");
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{command:?}: {said}");
    String::from_utf8_lossy(&done.stdout).trim().to_owned()
}

fn main() {
    println!("cargo:rerun-if-changed=swift/Reload.swift");
    println!("cargo:rerun-if-env-changed=SPIKE_DIR");
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    let sdk = output(Command::new("xcrun").args(["--sdk", "macosx", "--show-sdk-path"]));
    let object = Path::new(&out).join("Reload.o");
    output(
        Command::new("xcrun")
            .args(["swiftc", "-emit-object", "-wmo", "-parse-as-library", "-O"])
            .args(["-module-name", "SpikeReload", "-swift-version", "6"])
            .args(["-target", "arm64-apple-macos15.0", "-sdk", &sdk, "-o"])
            .arg(&object)
            .arg("swift/Reload.swift"),
    );
    println!("cargo:rustc-link-arg-bins={}", object.display());
    println!("cargo:rustc-link-arg-bins=-L{sdk}/usr/lib/swift");
    let kept = std::env::var("SPIKE_DIR").expect("run this with build.sh, which sets SPIKE_DIR");
    println!("cargo:rustc-env=SPIKE_DIR={kept}");
}
