//! The two patched crates in vendor/ are the ones the app is built from.
//!
//! Cargo uses a copy under `[patch.crates-io]` only while its version is the one the lock
//! file asks for. After an update that asks for another version it builds the crate from
//! crates.io instead and only warns, and the writing-tool fixes would be gone without a
//! failure (vendor/README.md). A crate built from vendor/ has no `source` line in
//! Cargo.lock; one from crates.io has a registry source.

use std::collections::HashMap;

/// A package in the lock file: its version, where it comes from, and its dependencies as
/// the lock file names them ("name" or "name version").
struct Package {
    version: String,
    source: Option<String>,
    dependencies: Vec<String>,
}

fn lock_file() -> Result<HashMap<String, Vec<Package>>, String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock");
    let text = std::fs::read_to_string(path).map_err(|error| format!("reading {path}: {error}"))?;
    let mut packages: HashMap<String, Vec<Package>> = HashMap::new();
    for block in text.split("[[package]]").skip(1) {
        let mut name = None;
        let mut package = Package {
            version: String::new(),
            source: None,
            dependencies: Vec::new(),
        };
        for line in block.lines() {
            let quoted = |line: &str| line.split('"').nth(1).map(str::to_string);
            if line.starts_with("name = ") {
                name = quoted(line);
            } else if line.starts_with("version = ") {
                package.version = quoted(line).unwrap_or_default();
            } else if line.starts_with("source = ") {
                package.source = quoted(line);
            } else if line.starts_with(" \"") {
                package.dependencies.extend(quoted(line));
            }
        }
        let name = name.ok_or_else(|| format!("a package in {path} has no name"))?;
        packages.entry(name).or_default().push(package);
    }
    Ok(packages)
}

/// The version of `crate_name` that `dependent` is locked to.
fn locked_dependency(
    packages: &HashMap<String, Vec<Package>>,
    dependent: &str,
    crate_name: &str,
) -> Result<String, String> {
    let users = packages
        .get(dependent)
        .ok_or_else(|| format!("{dependent} is not in Cargo.lock"))?;
    let versions = packages
        .get(crate_name)
        .ok_or_else(|| format!("{crate_name} is not in Cargo.lock"))?;
    for user in users {
        for dependency in &user.dependencies {
            let mut parts = dependency.split(' ');
            if parts.next() != Some(crate_name) {
                continue;
            }
            return match parts.next() {
                Some(version) => Ok(version.to_string()),
                // Named without a version: there is only one in the lock file.
                None => versions
                    .first()
                    .map(|package| package.version.clone())
                    .ok_or_else(|| format!("{crate_name} is not in Cargo.lock")),
            };
        }
    }
    Err(format!("{dependent} does not depend on {crate_name}"))
}

#[test]
fn every_gpui_base_is_the_patched_copy() -> Result<(), String> {
    let packages = lock_file()?;
    let copies = packages
        .get("gpui-base")
        .ok_or("gpui-base is not in Cargo.lock")?;
    for copy in copies {
        if let Some(source) = &copy.source {
            return Err(format!(
                "Cargo.lock takes gpui-base {} from {source}, not from vendor/gpui-base: \
                 run scripts/vendor.sh gpui-base {} (vendor/README.md)",
                copy.version, copy.version
            ));
        }
    }
    Ok(())
}

#[test]
fn gpuis_accesskit_macos_is_the_patched_copy() -> Result<(), String> {
    let packages = lock_file()?;
    // The one GPUI's macOS platform builds with. Another version in the lock file, for a
    // crate the app is not built with, is left alone.
    let version = locked_dependency(&packages, "gpui_platform_macos", "accesskit_macos")?;
    let copy = packages
        .get("accesskit_macos")
        .and_then(|copies| copies.iter().find(|copy| copy.version == version))
        .ok_or_else(|| format!("accesskit_macos {version} is not in Cargo.lock"))?;
    match &copy.source {
        None => Ok(()),
        Some(source) => Err(format!(
            "Cargo.lock takes accesskit_macos {version} from {source}, not from \
             vendor/accesskit_macos: run scripts/vendor.sh accesskit_macos {version} \
             (vendor/README.md)"
        )),
    }
}
