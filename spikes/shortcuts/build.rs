//! Compiles the Swift of the app into one object and links it into the Rust program.
//!
//! It uses whatever developer tools are selected. The Command Line Tools are enough.

use std::path::Path;
use std::process::Command;

fn output(command: &mut Command) -> String {
    let done = command.output().expect("could not run a command");
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{command:?}: {said}");
    String::from_utf8_lossy(&done.stdout).trim().to_owned()
}

fn main() {
    println!("cargo:rerun-if-changed=swift");
    println!("cargo:rerun-if-env-changed=DEVELOPER_DIR");
    println!("cargo:rerun-if-env-changed=SPIKE_DIR");
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    let sdk = output(Command::new("xcrun").args(["--sdk", "macosx", "--show-sdk-path"]));
    let object = Path::new(&out).join("Shortcuts.o");
    output(
        Command::new("xcrun")
            .args(["swiftc", "-emit-object", "-wmo", "-parse-as-library", "-O"])
            .args(["-module-name", "SpikeShortcuts", "-swift-version", "6"])
            .args(["-target", "arm64-apple-macos15.0", "-sdk", &sdk])
            .args([
                "-emit-const-values",
                "-Xfrontend",
                "-const-gather-protocols-file",
            ])
            .args(["-Xfrontend", "swift/protocols.json"])
            .arg("-emit-const-values-path")
            .arg(Path::new(&out).join("Shortcuts.swiftconstvalues"))
            .arg("-o")
            .arg(&object)
            // Whole, because the metadata tool looks for the path that the compiler was given.
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("swift/Intents.swift")),
    );
    println!(
        "cargo:rustc-link-arg-bin=spike-shortcuts={}",
        object.display()
    );
    println!("cargo:rustc-link-arg-bin=spike-shortcuts=-L{sdk}/usr/lib/swift");
    // Where build.sh finds them.
    let kept = std::env::var("SPIKE_DIR").expect("run this with build.sh, which sets SPIKE_DIR");
    println!("cargo:rustc-env=SPIKE_DIR={kept}");
    std::fs::create_dir_all(&kept).expect("SPIKE_DIR");
    std::fs::copy(
        Path::new(&out).join("Shortcuts.swiftconstvalues"),
        Path::new(&kept).join("Shortcuts.swiftconstvalues"),
    )
    .expect("the constant values");
}
