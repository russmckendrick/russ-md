//! Opening the app at login (the plan, sections 3.3 and 3.12).
//!
//! macOS keeps the list of what opens at login, and the user can change it in System
//! Settings without the app knowing. So the app keeps no setting of its own for this:
//! what it shows is what the system says, read each time it is shown. This module is the
//! part of that with no system call in it: what the system's answer means, whether a
//! program is running from inside an app bundle, which is the only place it can be
//! registered from, and whether that bundle is a temporary copy macOS made of it.

use std::path::{Path, PathBuf};

/// Whether the app opens at login, as the system has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginItem {
    /// The app is not registered to open at login.
    Off,
    /// The app is registered and will open at login.
    On,
    /// The app is registered, but the user has to allow it in System Settings → General →
    /// Login Items before it will open. This is also what the system says after the user
    /// has turned the app off there.
    NeedsApproval,
    /// This copy of the program cannot be registered: it is not running from an app
    /// bundle, or it is a development build.
    NotInstalled,
    /// This copy is running from a temporary, read-only place that macOS made for it (App
    /// Translocation). macOS does that for an app opened from its disk image, or from the
    /// folder it was downloaded to, before it has been moved. The place is gone by the
    /// next login, so a registration made from it would open nothing; the app has to be
    /// moved to Applications and opened from there first.
    Translocated,
}

impl LoginItem {
    /// What a status from `SMAppService` means. The numbers are the framework's:
    /// 0 not registered, 1 enabled, 2 requires approval, 3 not found. The system says
    /// "not found" of an app it has never been asked to register as readily as "not
    /// registered", so both are off, as is a number this version does not know.
    pub fn from_status(status: i64) -> LoginItem {
        match status {
            1 => LoginItem::On,
            2 => LoginItem::NeedsApproval,
            _ => LoginItem::Off,
        }
    }

    /// Whether the app has been registered, allowed yet or not: what a switch shows.
    pub fn registered(self) -> bool {
        matches!(self, LoginItem::On | LoginItem::NeedsApproval)
    }

    /// Whether asking for the other state can do anything.
    pub fn can_change(self) -> bool {
        !matches!(self, LoginItem::NotInstalled | LoginItem::Translocated)
    }
}

/// Why the program at `executable` cannot be registered, or `None` when it can: it is in
/// an app bundle that macOS is not running from a temporary copy. Whether it is a
/// release build is the app's to add, since only the app knows how it was built.
pub fn unavailable(executable: &Path) -> Option<LoginItem> {
    match bundle_of(executable) {
        None => Some(LoginItem::NotInstalled),
        Some(bundle) if translocated(&bundle) => Some(LoginItem::Translocated),
        Some(_) => None,
    }
}

/// Whether `path` is inside the temporary place macOS runs a translocated app from:
/// a folder named `AppTranslocation`, which macOS keeps under the user's temporary
/// folder in `/private/var/folders`. Only a whole component counts, so a folder of the
/// user's whose name merely holds the word does not.
pub fn translocated(path: &Path) -> bool {
    path.components()
        .any(|part| part.as_os_str() == "AppTranslocation")
}

/// The app bundle the program at `executable` is running from: the folder ending in
/// `.app` that holds it at `Contents/MacOS/`. `None` for a program anywhere else, such
/// as one run from a build folder.
pub fn bundle_of(executable: &Path) -> Option<PathBuf> {
    let macos = executable.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let named = |path: &Path, name: &str| path.file_name().is_some_and(|found| found == name);
    let is_app = bundle
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("app"));
    (named(macos, "MacOS") && named(contents, "Contents") && is_app).then(|| bundle.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_s_status_is_read_as_what_a_switch_shows() {
        assert_eq!(LoginItem::from_status(0), LoginItem::Off);
        assert_eq!(LoginItem::from_status(1), LoginItem::On);
        assert_eq!(LoginItem::from_status(2), LoginItem::NeedsApproval);
        // "Not found", and anything a later macOS might add, is not a registration.
        assert_eq!(LoginItem::from_status(3), LoginItem::Off);
        assert_eq!(LoginItem::from_status(99), LoginItem::Off);
        assert_eq!(LoginItem::from_status(-1), LoginItem::Off);

        assert!(LoginItem::On.registered());
        assert!(LoginItem::NeedsApproval.registered());
        assert!(!LoginItem::Off.registered());
        assert!(!LoginItem::NotInstalled.registered());
    }

    #[test]
    fn only_an_installed_copy_can_be_changed() {
        assert!(LoginItem::Off.can_change());
        assert!(LoginItem::On.can_change());
        assert!(LoginItem::NeedsApproval.can_change());
        assert!(!LoginItem::NotInstalled.can_change());
        assert!(!LoginItem::Translocated.can_change());
        assert!(!LoginItem::Translocated.registered());
    }

    #[test]
    fn a_copy_macos_runs_from_a_temporary_place_cannot_be_registered() {
        // The shape of the path macOS gives a translocated app, run from a disk image or
        // from Downloads before it has been moved.
        let moved_aside = "/private/var/folders/3n/xyz_0000gn/T/AppTranslocation/\
                           0F1E2D3C-0000-4000-8000-000000000000/d/Russ.MD.app/Contents/MacOS/russmd";
        assert!(translocated(Path::new(moved_aside)));
        assert_eq!(
            unavailable(Path::new(moved_aside)),
            Some(LoginItem::Translocated)
        );

        // Installed, or anywhere else the user has put it, it can be.
        for placed in [
            "/Applications/Russ.MD.app/Contents/MacOS/russmd",
            "/Users/someone/Applications/Russ.MD.app/Contents/MacOS/russmd",
            "/Volumes/Russ.MD/Russ.MD.app/Contents/MacOS/russmd",
            // A folder of the user's whose name only holds the word.
            "/Users/someone/AppTranslocation notes/Russ.MD.app/Contents/MacOS/russmd",
            "/Users/someone/MyAppTranslocation/Russ.MD.app/Contents/MacOS/russmd",
        ] {
            assert!(!translocated(Path::new(placed)), "{placed:?}");
            assert_eq!(unavailable(Path::new(placed)), None, "{placed:?}");
        }

        // A program outside a bundle is not installed, wherever it is.
        assert_eq!(
            unavailable(Path::new(
                "/Users/someone/Code/russ-md/target/release/russmd"
            )),
            Some(LoginItem::NotInstalled)
        );
        assert_eq!(
            unavailable(Path::new(
                "/private/var/folders/T/AppTranslocation/x/russmd"
            )),
            Some(LoginItem::NotInstalled)
        );
    }

    #[test]
    fn a_program_is_in_a_bundle_only_at_contents_macos() {
        assert_eq!(
            bundle_of(Path::new("/Applications/Russ.MD.app/Contents/MacOS/russmd")),
            Some(PathBuf::from("/Applications/Russ.MD.app"))
        );
        assert_eq!(
            bundle_of(Path::new(
                "/Users/someone/Desktop/Russ.MD.APP/Contents/MacOS/russmd"
            )),
            Some(PathBuf::from("/Users/someone/Desktop/Russ.MD.APP"))
        );
        for elsewhere in [
            "/Users/someone/Code/russ-md/target/debug/russmd",
            "/Users/someone/Code/russ-md/target/release/russmd",
            "/Applications/Russ.MD.app/Contents/Resources/russmd",
            "/Applications/Russ.MD.app/Contents/MacOS/helpers/russmd",
            "/Applications/Russ.MD/Contents/MacOS/russmd",
            "/Contents/MacOS/russmd",
            "russmd",
            "",
        ] {
            assert_eq!(bundle_of(Path::new(elsewhere)), None, "{elsewhere:?}");
        }
    }
}
