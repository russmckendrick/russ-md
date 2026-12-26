//! A folder outside the app, chosen in the system's picker and come back to later.
//!
//! iOS lets an app into such a folder only through the URL the picker hands over. To come
//! back after a relaunch the app keeps a bookmark made from that URL, resolves it, and asks
//! for access before it touches a file.

use std::{fs, os::ios::fs::MetadataExt as _, path::PathBuf, time::Instant};

use async_channel::{Receiver, Sender};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{
    NSArray, NSData, NSProcessInfo, NSURL, NSURLBookmarkCreationOptions,
    NSURLBookmarkResolutionOptions,
};
use objc2_ui_kit::{UIApplication, UIDocumentPickerDelegate, UIDocumentPickerViewController};
use objc2_uniform_type_identifiers::UTTypeFolder;
use russmd_core::cloud;

use crate::report::tell;

type Picked = Option<Retained<NSURL>>;

pub struct Ivars {
    picked: Sender<Picked>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[name = "SpikeFolderDelegate"]
    #[ivars = Ivars]
    pub struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UIDocumentPickerDelegate for Delegate {
        #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
        fn picked(&self, _: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
            self.ivars().picked.try_send(urls.firstObject()).ok();
        }

        #[unsafe(method(documentPickerWasCancelled:))]
        fn cancelled(&self, _: &UIDocumentPickerViewController) {
            self.ivars().picked.try_send(None).ok();
        }
    }
);

/// Shows the system's folder picker. The picker holds its delegate weakly, so the caller
/// keeps it until there is an answer.
pub fn choose() -> Option<(Receiver<Picked>, Retained<Delegate>)> {
    let main = MainThreadMarker::new()?;
    #[allow(deprecated)] // The spike has one scene.
    let window = UIApplication::sharedApplication(main).keyWindow()?;
    let controller = window.rootViewController()?;
    let (sender, receiver) = async_channel::bounded(1);
    let delegate = Delegate::alloc(main).set_ivars(Ivars { picked: sender });
    let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
    let types = NSArray::from_slice(&[unsafe { UTTypeFolder }]);
    let picker = UIDocumentPickerViewController::initForOpeningContentTypes(
        UIDocumentPickerViewController::alloc(main),
        &types,
    );
    picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    controller.presentViewController_animated_completion(&picker, true, None);
    Some((receiver, delegate))
}

/// Access to a chosen folder, which ends when this is dropped.
pub struct Access {
    url: Retained<NSURL>,
    pub path: PathBuf,
}

impl Access {
    pub fn start(url: Retained<NSURL>) -> Option<Self> {
        let granted = unsafe { url.startAccessingSecurityScopedResource() };
        let path = PathBuf::from(url.path()?.to_string());
        tell!("folder: access granted: {granted}, {}", path.display());
        granted.then_some(Self { url, path })
    }
}

impl Drop for Access {
    fn drop(&mut self) {
        unsafe { self.url.stopAccessingSecurityScopedResource() };
        tell!("folder: access given back");
    }
}

fn kept(name: &str) -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join("Library/Application Support/Spike").join(name)
}

/// Keeps a bookmark for the folder, and its plain path for [`control`].
pub fn keep(access: &Access) {
    let made = access
        .url
        .bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
            NSURLBookmarkCreationOptions(0),
            None,
            None,
        );
    match made {
        Ok(bookmark) => {
            let bytes = bookmark.to_vec();
            let place = kept("bookmark");
            let written = fs::create_dir_all(place.parent().unwrap_or(&place))
                .and_then(|()| fs::write(&place, &bytes))
                .and_then(|()| fs::write(kept("path"), access.path.to_string_lossy().as_bytes()));
            tell!(
                "folder: bookmark of {} bytes kept: {written:?}",
                bytes.len()
            );
        }
        Err(error) => tell!("folder: no bookmark: {}", error.localizedDescription()),
    }
}

/// Whether the folder can be read by its path alone, before access is asked for. On a phone
/// it should not be. If it can be here, the simulator is not holding the app to its sandbox,
/// and what [`resume`] shows is only that the bookmark leads back to the folder.
pub fn control() {
    let Ok(path) = fs::read_to_string(kept("path")) else {
        return;
    };
    match fs::read_dir(&path) {
        Ok(entries) => tell!(
            "folder: CONTROL read {} entries by path alone, with no access",
            entries.count()
        ),
        Err(error) => tell!("folder: CONTROL refused by path alone: {error}"),
    }
}

/// Comes back to the folder chosen before, if there is one.
pub fn resume() -> Option<Access> {
    let bytes = fs::read(kept("bookmark")).ok()?;
    let start = Instant::now();
    let mut stale = Bool::NO;
    let resolved = unsafe {
        NSURL::initByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
            NSURL::alloc(),
            &NSData::with_bytes(&bytes),
            NSURLBookmarkResolutionOptions(0),
            None,
            &mut stale,
        )
    };
    match resolved {
        Ok(url) => {
            tell!(
                "folder: bookmark resolved in {:?}, stale: {}",
                start.elapsed(),
                stale.as_bool()
            );
            let access = Access::start(url)?;
            if stale.as_bool() {
                keep(&access);
            }
            Some(access)
        }
        Err(error) => {
            tell!("folder: not resolved: {}", error.localizedDescription());
            None
        }
    }
}

/// How many files this process has open, and how many it may.
pub fn open_files() -> String {
    let open = fs::read_dir("/dev/fd").map(Iterator::count).unwrap_or(0);
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) };
    format!("{open} files open of {} allowed", limit.rlim_cur)
}

/// Whether a file's contents have not been downloaded. `core::cloud` asks this only on macOS.
pub fn in_cloud(metadata: &fs::Metadata) -> bool {
    cloud::flags_are_dataless(metadata.st_flags())
}

/// What the spike is running on.
pub fn system() -> String {
    format!(
        "{}, {}, {} build",
        NSProcessInfo::processInfo().operatingSystemVersionString(),
        if cfg!(target_abi = "sim") {
            "simulator"
        } else {
            "DEVICE"
        },
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    )
}
