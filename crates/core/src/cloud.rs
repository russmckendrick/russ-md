//! Notes a sync client has not downloaded yet (the plan, section 3.6).
//!
//! iCloud Drive, OneDrive, Dropbox and Google Drive keep a folder on the Mac through the
//! File Provider system, and may leave a file there as a name with no contents until it
//! is wanted. macOS calls such a file dataless.
//!
//! What Apple's Technical Note TN3150, "Getting ready for dataless files", says:
//!
//! - A dataless file is recognised by asking for its flags with `stat` or `getattrlist`
//!   and testing the `SF_DATALESS` bit.
//! - Accessing a dataless file makes the system materialise it, which is its word for
//!   fetching the contents. That can be slow, and is to be done off the main thread.
//! - A program can opt out of materialising, and then gets `EDEADLK` in place of the
//!   contents. The app does not opt out. The note names `ETIMEDOUT` as a sign of a fetch
//!   that did not finish.
//!
//! What follows from that and is relied on here, without the note saying it in so many
//! words: that asking for the flags does not itself fetch the file, since it is the
//! check the note gives for deciding whether to; and that a read of a dataless file
//! waits for the contents and returns them, or fails with an error when they cannot be
//! had.
//!
//! So the app has nothing of its own to do to fetch a note but read it, which it already
//! does off the main thread, and the one thing it must not do is read every note as it
//! lists them: that would download the whole folder at launch. The scan in
//! [`crate::library`] asks here first and leaves a dataless note unread.
//!
//! None of this has been checked against a real sync service. A development build is
//! never pointed at one, and a file cannot be made dataless by hand, since the flag is
//! the system's to set. The tests give the scan a made-up answer in place of this one.
//!
//! Older versions of macOS had iCloud Drive stand a hidden `.Name.md.icloud` file in
//! place of a note it had not downloaded. Those are hidden files, the scan passes over
//! them, and this module does nothing about them.

use std::fs::Metadata;

/// The bit of a file's flags that says its contents are not on this Mac: `SF_DATALESS`
/// in `<sys/stat.h>`.
pub const SF_DATALESS: u32 = 0x4000_0000;

/// Whether flags from `stat` are those of a file whose contents have not been downloaded.
pub fn flags_are_dataless(flags: u32) -> bool {
    flags & SF_DATALESS != 0
}

/// Whether the file these are the details of has not been downloaded. Nothing is read
/// from the file to find out.
#[cfg(target_os = "macos")]
pub fn is_dataless(metadata: &Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;
    flags_are_dataless(metadata.st_flags())
}

/// Whether the file these are the details of has not been downloaded. Only macOS has
/// such files.
#[cfg(not(target_os = "macos"))]
pub fn is_dataless(_: &Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flag_is_the_one_in_the_system_header() {
        // `#define SF_DATALESS 0x40000000` in the macOS SDK's `sys/stat.h`.
        assert!(flags_are_dataless(0x4000_0000));
        assert!(flags_are_dataless(0x4000_0020));
        // Other flags a file may carry: hidden, compressed, archived, restricted.
        for flags in [0, 0x8000, 0x20, 0x0001_0000, 0x0008_0000] {
            assert!(!flags_are_dataless(flags), "{flags:#x}");
        }
    }

    #[test]
    fn a_file_written_here_has_its_contents() {
        let dir = tempfile::tempdir().ok();
        let path = dir.as_ref().map(|dir| dir.path().join("Note.md"));
        let metadata = path.and_then(|path| {
            std::fs::write(&path, "# Note\n").ok()?;
            std::fs::metadata(&path).ok()
        });
        assert_eq!(metadata.as_ref().map(is_dataless), Some(false));
    }
}
