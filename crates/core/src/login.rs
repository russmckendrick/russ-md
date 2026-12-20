//! Opening the app at login (the plan, sections 3.3 and 3.12).
//!
//! macOS keeps the list of what opens at login, and the user can change it in System
//! Settings without the app knowing. So the app keeps no setting of its own for this:
//! what it shows is what the system says, read each time it is shown. This module is the
//! part of that with no system call in it: what the system's answer means, and whether a
//! program is running from inside an app bundle, which is the only place it can be
//! registered from.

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
        self != LoginItem::NotInstalled
    }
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
