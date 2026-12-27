//! Where notes could live: the first-run choices (the plan, section 3.4).
//!
//! Only locations that exist on this Mac are offered. Detection looks at folders and
//! nothing else, and never creates anything; [`prepare`] creates the chosen folder.

use std::fs;
use std::path::{Path, PathBuf};

use crate::{Error, Result, lang};

/// The name of the notes folder the app proposes inside each location.
pub const FOLDER_NAME: &str = crate::APP_NAME;

/// A kind of place the notes folder can be put.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocationKind {
    ICloudDrive,
    OneDrive,
    Dropbox,
    GoogleDrive,
    OnThisMac,
}

/// One first-run choice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    pub kind: LocationKind,
    /// The name shown to the user: "iCloud Drive", "OneDrive (Personal)".
    pub label: String,
    /// The notes folder this choice would use. It may not exist yet.
    pub folder: PathBuf,
}

/// The locations that exist under `home`, in the order they are offered.
pub fn detect(home: &Path) -> Vec<Location> {
    let mut found = Vec::new();

    let icloud = home
        .join("Library")
        .join("Mobile Documents")
        .join("com~apple~CloudDocs");
    if icloud.is_dir() {
        found.push(Location {
            kind: LocationKind::ICloudDrive,
            label: "iCloud Drive".into(),
            folder: icloud.join(FOLDER_NAME),
        });
    }

    let cloud_storage = sorted_folders(&home.join("Library").join("CloudStorage"));

    for (name, path) in &cloud_storage {
        if let Some(account) = name.strip_prefix("OneDrive") {
            found.push(Location {
                kind: LocationKind::OneDrive,
                label: with_account("OneDrive", account),
                folder: path.join(FOLDER_NAME),
            });
        }
    }

    let mut dropbox_found = false;
    for (name, path) in &cloud_storage {
        if let Some(account) = name.strip_prefix("Dropbox") {
            dropbox_found = true;
            found.push(Location {
                kind: LocationKind::Dropbox,
                label: with_account("Dropbox", account),
                folder: path.join(FOLDER_NAME),
            });
        }
    }
    let legacy_dropbox = home.join("Dropbox");
    if !dropbox_found && legacy_dropbox.is_dir() {
        found.push(Location {
            kind: LocationKind::Dropbox,
            label: "Dropbox".into(),
            folder: legacy_dropbox.join(FOLDER_NAME),
        });
    }

    for (name, path) in &cloud_storage {
        if let Some(account) = name.strip_prefix("GoogleDrive") {
            let my_drive = path.join("My Drive");
            if my_drive.is_dir() {
                found.push(Location {
                    kind: LocationKind::GoogleDrive,
                    label: with_account("Google Drive", account),
                    folder: my_drive.join(FOLDER_NAME),
                });
            }
        }
    }

    let documents = home.join("Documents");
    if documents.is_dir() {
        found.push(Location {
            kind: LocationKind::OnThisMac,
            label: lang::settings::on_this_mac().into(),
            folder: documents.join(FOLDER_NAME),
        });
    }

    found
}

/// Makes sure the chosen notes folder exists, creating it if it does not.
pub fn prepare(folder: &Path) -> Result<()> {
    fs::create_dir_all(folder)
        .map_err(|error| Error::io(lang::doing::to_create_the_notes_folder(), folder, error))
}

/// The path with the home folder written as `~`, for showing to the user.
pub fn display_path(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// "OneDrive" plus the account part of a `CloudStorage` folder name, if it has one:
/// `OneDrive-Personal` gives "OneDrive (Personal)".
fn with_account(service: &str, suffix: &str) -> String {
    let account = suffix.trim_start_matches('-').trim();
    if account.is_empty() {
        service.to_string()
    } else {
        format!("{service} ({account})")
    }
}

/// The visible folders directly inside `dir`, by name. A folder that is missing or
/// cannot be read gives none.
fn sorted_folders(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut folders: Vec<(String, PathBuf)> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_string();
            let path = entry.path();
            (!name.starts_with('.') && path.is_dir()).then_some((name, path))
        })
        .collect();
    folders.sort();
    folders
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home_with(folders: &[&str]) -> Result<tempfile::TempDir> {
        let home = tempfile::tempdir()
            .map_err(|e| Error::io("create", Path::new("a temporary folder"), e))?;
        for folder in folders {
            let path = home.path().join(folder);
            fs::create_dir_all(&path).map_err(|e| Error::io("create", &path, e))?;
        }
        Ok(home)
    }

    fn labels(locations: &[Location]) -> Vec<&str> {
        locations.iter().map(|l| l.label.as_str()).collect()
    }

    #[test]
    fn an_empty_home_offers_nothing() -> Result<()> {
        let home = home_with(&[])?;
        assert!(detect(home.path()).is_empty());
        Ok(())
    }

    #[test]
    fn this_mac_today_offers_icloud_drive_and_documents() -> Result<()> {
        // iCloud Drive present, nothing under CloudStorage: the case in the plan.
        let home = home_with(&["Library/Mobile Documents/com~apple~CloudDocs", "Documents"])?;
        let found = detect(home.path());
        assert_eq!(labels(&found), ["iCloud Drive", "On this Mac"]);
        assert_eq!(
            found[0].folder,
            home.path()
                .join("Library/Mobile Documents/com~apple~CloudDocs/Russ.MD")
        );
        assert_eq!(found[1].folder, home.path().join("Documents/Russ.MD"));
        assert_eq!(found[1].kind, LocationKind::OnThisMac);
        Ok(())
    }

    #[test]
    fn each_onedrive_account_gets_a_row() -> Result<()> {
        let home = home_with(&[
            "Library/CloudStorage/OneDrive-Personal",
            "Library/CloudStorage/OneDrive-Contoso",
            "Documents",
        ])?;
        let found = detect(home.path());
        assert_eq!(
            labels(&found),
            ["OneDrive (Contoso)", "OneDrive (Personal)", "On this Mac"]
        );
        assert_eq!(
            found[1].folder,
            home.path()
                .join("Library/CloudStorage/OneDrive-Personal/Russ.MD")
        );
        Ok(())
    }

    #[test]
    fn dropbox_is_found_in_cloud_storage_or_in_the_home_folder() -> Result<()> {
        let modern = home_with(&["Library/CloudStorage/Dropbox"])?;
        let found = detect(modern.path());
        assert_eq!(labels(&found), ["Dropbox"]);
        assert_eq!(
            found[0].folder,
            modern.path().join("Library/CloudStorage/Dropbox/Russ.MD")
        );

        let legacy = home_with(&["Dropbox"])?;
        let found = detect(legacy.path());
        assert_eq!(labels(&found), ["Dropbox"]);
        assert_eq!(found[0].folder, legacy.path().join("Dropbox/Russ.MD"));

        // With both, the CloudStorage one is the live one.
        let both = home_with(&["Library/CloudStorage/Dropbox-Team", "Dropbox"])?;
        assert_eq!(labels(&detect(both.path())), ["Dropbox (Team)"]);
        Ok(())
    }

    #[test]
    fn google_drive_needs_its_my_drive_folder() -> Result<()> {
        let home = home_with(&[
            "Library/CloudStorage/GoogleDrive-someone@example.com/My Drive",
            "Library/CloudStorage/GoogleDrive-other@example.com",
        ])?;
        let found = detect(home.path());
        assert_eq!(labels(&found), ["Google Drive (someone@example.com)"]);
        assert_eq!(
            found[0].folder,
            home.path()
                .join("Library/CloudStorage/GoogleDrive-someone@example.com/My Drive/Russ.MD")
        );
        Ok(())
    }

    #[test]
    fn the_order_is_the_one_in_the_plan() -> Result<()> {
        let home = home_with(&[
            "Documents",
            "Library/CloudStorage/GoogleDrive-a@example.com/My Drive",
            "Library/CloudStorage/Dropbox",
            "Library/CloudStorage/OneDrive-Personal",
            "Library/Mobile Documents/com~apple~CloudDocs",
        ])?;
        assert_eq!(
            labels(&detect(home.path())),
            [
                "iCloud Drive",
                "OneDrive (Personal)",
                "Dropbox",
                "Google Drive (a@example.com)",
                "On this Mac"
            ]
        );
        Ok(())
    }

    #[test]
    fn files_and_hidden_folders_are_not_locations() -> Result<()> {
        let home = home_with(&["Library/CloudStorage/.OneDrive-hidden"])?;
        let file = home.path().join("Library/CloudStorage/OneDrive-file");
        fs::write(&file, "").map_err(|e| Error::io("write", &file, e))?;
        let documents = home.path().join("Documents");
        fs::write(&documents, "").map_err(|e| Error::io("write", &documents, e))?;
        assert!(detect(home.path()).is_empty());
        Ok(())
    }

    #[test]
    fn detection_creates_nothing_and_prepare_creates_the_folder() -> Result<()> {
        let home = home_with(&["Documents"])?;
        let found = detect(home.path());
        assert!(!found[0].folder.exists());
        prepare(&found[0].folder)?;
        assert!(found[0].folder.is_dir());
        // Preparing a folder that is already there is fine.
        prepare(&found[0].folder)?;
        Ok(())
    }

    #[test]
    fn paths_are_shown_with_a_tilde() {
        let home = Path::new("/Users/someone");
        assert_eq!(
            display_path(Path::new("/Users/someone/Documents/Russ.MD"), home),
            "~/Documents/Russ.MD"
        );
        assert_eq!(display_path(home, home), "~");
        assert_eq!(
            display_path(Path::new("/Volumes/Notes"), home),
            "/Volumes/Notes"
        );
    }
}
