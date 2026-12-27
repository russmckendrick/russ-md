//! Fetching one image from the network, when the user adds an image by its address
//! (decision 26 in the plan).
//!
//! It happens once, when the user asks: the bytes are saved into `assets/` and the note
//! links to that file. [`crate::clip`] fetches through here too, for the address of a
//! video or a page when it is pasted. Nothing else reads the network for a note: the read view and
//! the exports never fetch anything.
//!
//! The request is made by the system's own loader, `NSURLSession`, through
//! `objc2-foundation`, which the crate already uses for the Trash. That keeps a second
//! HTTP and TLS stack out of the app and leaves certificates and proxies to macOS. The
//! session is an ephemeral one: it keeps no cookies, no cache and no credentials, and
//! writes nothing to disk.
//!
//! [`image`] blocks until the image has arrived or the fetch has failed, so it is called
//! off the main thread.

// The browser's build of this crate fetches nothing.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::path::Path;

use crate::dates::Date;
use crate::images::{self, Added};
use crate::{Error, Result, lang};

/// The largest image that is fetched. Anything bigger is given up on part-way.
pub const LIMIT: u64 = 25 * 1024 * 1024;

/// How long a fetch may go without hearing from the server, and how long it may take in
/// all, in seconds.
const QUIET_SECONDS: f64 = 20.0;
const TOTAL_SECONDS: f64 = 90.0;

/// How much one fetch may bring back and how long it may take.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    /// The most bytes; anything bigger is given up on part-way.
    pub bytes: u64,
    /// Seconds without hearing from the server.
    pub quiet: f64,
    /// Seconds in all.
    pub total: f64,
}

/// The limits an image is fetched within.
const IMAGE: Limits = Limits {
    bytes: LIMIT,
    quiet: QUIET_SECONDS,
    total: TOTAL_SECONDS,
};

/// What a fetch brought back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetched {
    pub bytes: Vec<u8>,
    /// The name the server or the address gave the file. It is a suggestion from
    /// outside and is made safe before anything is saved under it.
    pub name: String,
    /// The address that answered, which is another when the server sent the fetch on.
    pub address: String,
}

/// How a server answered, without what it answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Reached {
    Answered {
        status: i64,
        /// Where the answer came from, which is another address when the asker was sent on.
        address: String,
    },
    /// There is no server of that name.
    NoSite,
    /// This Mac is not connected to anything.
    Offline,
    Failed,
}

/// The address the user typed, if it is one an image can be fetched from: `http` or
/// `https`, with a host. White space around it is dropped.
pub fn address(typed: &str) -> Result<String> {
    let typed = typed.trim();
    let refuse = |detail: &str| Error::Fetch {
        address: typed.to_owned(),
        detail: detail.to_owned(),
    };
    if typed.is_empty() {
        return Err(refuse(lang::fetching::no_address_was_given()));
    }
    if typed.contains(char::is_whitespace) {
        return Err(refuse(lang::fetching::an_address_has_no_spaces_in()));
    }
    let (scheme, rest) = typed
        .split_once("://")
        .ok_or_else(|| refuse(lang::fetching::the_address_must_begin_http_or()))?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return Err(refuse(lang::fetching::only_http_and_https_addresses_are()));
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() {
        return Err(refuse(lang::fetching::the_address_names_no_server()));
    }
    Ok(typed.to_owned())
}

/// Fetches the image at `address` and saves it into the folder in `assets/` for `date`,
/// in the notes folder at `root`. What comes back must be an image, whatever the server calls it; anything else
/// is refused and nothing is written.
pub fn add_image(root: &Path, date: Date, address: &str) -> Result<Added> {
    save(root, date, address, &image(address)?)
}

/// The second half of [`add_image`]: saves what was fetched from `address`.
pub fn save(root: &Path, date: Date, address: &str, fetched: &Fetched) -> Result<Added> {
    if images::Kind::sniff(&fetched.bytes).is_none() {
        return Err(Error::Fetch {
            address: address.trim().to_owned(),
            detail: lang::fetching::what_is_at_that_address_is().to_owned(),
        });
    }
    images::save(root, date, &fetched.name, &fetched.bytes)
}

/// The last piece of an address's path, as a name to fall back on.
fn name_in(address: &str) -> String {
    let without_query = address.split(['?', '#']).next().unwrap_or(address);
    let after_host = without_query
        .split_once("://")
        .map_or(without_query, |(_, rest)| rest);
    match after_host.split_once('/') {
        Some((_, path)) => path
            .rsplit('/')
            .find(|piece| !piece.is_empty())
            .map(percent_decode)
            .unwrap_or_default(),
        None => String::new(),
    }
}

fn percent_decode(piece: &str) -> String {
    let bytes = piece.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = |at: usize| bytes.get(at).and_then(|byte| (*byte as char).to_digit(16));
        if bytes[index] == b'%'
            && let (Some(high), Some(low)) = (hex(index + 1), hex(index + 2))
        {
            decoded.push((high * 16 + low) as u8);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// Fetches what is at `address`. Blocks until it has arrived, failed, grown past
/// [`LIMIT`] or run out of time.
#[cfg(target_os = "macos")]
pub fn image(address: &str) -> Result<Fetched> {
    system::fetch(&self::address(address)?, IMAGE, &mut |_, _| {})
}

/// Fetches what is at `address`, which must already be a web address, within `limits`,
/// telling `progress` how many bytes have arrived and how many are expected, when the
/// server says. Blocks, so it is called off the main thread. Used for updates.
#[cfg(target_os = "macos")]
pub(crate) fn get(
    address: &str,
    limits: Limits,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<Fetched> {
    system::fetch(address, limits, progress)
}

/// Only the macOS loader is known.
#[cfg(not(target_os = "macos"))]
pub fn image(address: &str) -> Result<Fetched> {
    Err(Error::Fetch {
        address: self::address(address)?,
        detail: lang::fetching::fetching_is_only_known_on_macos().to_owned(),
    })
}

/// Asks `address` and stops as soon as the server begins to answer. Blocks, so it is called
/// off the main thread.
#[cfg(target_os = "macos")]
pub(crate) fn reach(address: &str, limits: Limits) -> Reached {
    system::reach(address, limits)
}

/// Only the macOS loader is known.
#[cfg(not(target_os = "macos"))]
pub(crate) fn reach(_: &str, _: Limits) -> Reached {
    Reached::Failed
}

/// Only the macOS loader is known.
#[cfg(not(target_os = "macos"))]
pub(crate) fn get(
    address: &str,
    _: Limits,
    _: &mut dyn FnMut(u64, Option<u64>),
) -> Result<Fetched> {
    Err(Error::Fetch {
        address: address.to_owned(),
        detail: lang::fetching::fetching_is_only_known_on_macos().to_owned(),
    })
}

// The loader is Objective-C: handing it a block and reading what it hands back cannot be
// done without `unsafe`. Each use says why it is sound.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod system {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2_foundation::{
        NSData, NSError, NSHTTPURLResponse, NSString, NSURL, NSURLErrorCannotFindHost,
        NSURLErrorDataNotAllowed, NSURLErrorDomain, NSURLErrorNotConnectedToInternet,
        NSURLRequestCachePolicy, NSURLResponse, NSURLSession, NSURLSessionConfiguration,
        NSURLSessionDataTask,
    };

    use super::{Fetched, Limits, Reached, name_in};
    use crate::{Error, Result, lang};

    /// What the loader's callback hands back to the thread that is waiting.
    type Outcome = std::result::Result<Answer, Failure>;

    /// What went wrong, and which of the loader's own errors it was.
    struct Failure {
        detail: String,
        code: Option<isize>,
    }

    fn told(detail: &str) -> Failure {
        Failure {
            detail: detail.to_owned(),
            code: None,
        }
    }

    struct Answer {
        bytes: Vec<u8>,
        status: Option<i64>,
        name: Option<String>,
        address: Option<String>,
    }

    /// A fetch that has begun.
    struct Begun {
        session: Retained<NSURLSession>,
        task: Retained<NSURLSessionDataTask>,
        receiver: mpsc::Receiver<Outcome>,
    }

    fn status_of(response: &NSURLResponse) -> Option<i64> {
        // SAFETY: the pointer is of a live reference, and retaining it gives another.
        unsafe { Retained::retain(std::ptr::from_ref(response).cast_mut()) }
            .and_then(|response| response.downcast::<NSHTTPURLResponse>().ok())
            .map(|response| response.statusCode() as i64)
    }

    fn address_of(response: &NSURLResponse) -> Option<String> {
        let url = response.URL()?;
        Some(url.absoluteString()?.to_string())
    }

    /// `None` if the address cannot be read.
    fn begin(address: &str, limits: Limits) -> Option<Begun> {
        let url = NSURL::URLWithString(&NSString::from_str(address))?;

        let configuration = NSURLSessionConfiguration::ephemeralSessionConfiguration();
        configuration.setTimeoutIntervalForRequest(limits.quiet);
        configuration.setTimeoutIntervalForResource(limits.total);
        configuration.setRequestCachePolicy(NSURLRequestCachePolicy::ReloadIgnoringLocalCacheData);
        configuration.setHTTPShouldSetCookies(false);
        configuration.setWaitsForConnectivity(false);
        let session = NSURLSession::sessionWithConfiguration(&configuration);

        let (sender, receiver) = mpsc::channel::<Outcome>();
        let done = RcBlock::new(
            move |data: *mut NSData, response: *mut NSURLResponse, error: *mut NSError| {
                // SAFETY: the loader passes either null or a valid object for each of the
                // three, and they stay valid for the length of this call. Everything
                // needed is copied out before the block returns.
                let outcome = unsafe {
                    if let Some(error) = error.as_ref() {
                        let ours = error.domain().isEqualToString(NSURLErrorDomain);
                        Err(Failure {
                            detail: error.localizedDescription().to_string(),
                            code: ours.then(|| error.code()),
                        })
                    } else {
                        let bytes = data.as_ref().map(NSData::to_vec).unwrap_or_default();
                        let response = response.as_ref();
                        let status = response.and_then(status_of);
                        let name = response
                            .and_then(NSURLResponse::suggestedFilename)
                            .map(|name| name.to_string());
                        let address = response.and_then(address_of);
                        Ok(Answer {
                            bytes,
                            status,
                            name,
                            address,
                        })
                    }
                };
                // The waiting thread may have given up; then nobody is listening.
                let _ = sender.send(outcome);
            },
        );
        // SAFETY: the block captures only a channel's sending end, which may be used from
        // any thread, so it is sendable as the loader requires.
        let task = unsafe { session.dataTaskWithURL_completionHandler(&url, &done) };
        task.resume();
        Some(Begun {
            session,
            task,
            receiver,
        })
    }

    pub(super) fn reach(address: &str, limits: Limits) -> Reached {
        let Some(begun) = begin(address, limits) else {
            return Reached::Failed;
        };
        let started = Instant::now();
        let reached = loop {
            let answered = |status, at: Option<String>| Reached::Answered {
                status,
                address: at.unwrap_or_else(|| address.to_owned()),
            };
            match begun.receiver.recv_timeout(Duration::from_millis(50)) {
                Ok(Ok(answer)) => {
                    break answer
                        .status
                        .map_or(Reached::Failed, |status| answered(status, answer.address));
                }
                Ok(Err(failure)) => {
                    break match failure.code {
                        Some(code) if code == NSURLErrorCannotFindHost => Reached::NoSite,
                        Some(code)
                            if code == NSURLErrorNotConnectedToInternet
                                || code == NSURLErrorDataNotAllowed =>
                        {
                            Reached::Offline
                        }
                        _ => Reached::Failed,
                    };
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break Reached::Failed,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            // The head of the answer is here before the rest of it, and is all that is asked.
            if let Some(response) = begun.task.response()
                && let Some(status) = status_of(&response)
            {
                break answered(status, address_of(&response));
            }
            if started.elapsed() > Duration::from_secs_f64(limits.total + 10.0) {
                break Reached::Failed;
            }
        };
        begun.task.cancel();
        begun.session.finishTasksAndInvalidate();
        reached
    }

    pub(super) fn fetch(
        address: &str,
        limits: Limits,
        progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<Fetched> {
        let failed = |detail: String| Error::Fetch {
            address: address.to_owned(),
            detail,
        };
        let Begun {
            session,
            task,
            receiver,
        } = begin(address, limits)
            .ok_or_else(|| failed(lang::fetching::the_address_cannot_be_read().into()))?;

        let started = Instant::now();
        let outcome = loop {
            match receiver.recv_timeout(Duration::from_millis(50)) {
                Ok(outcome) => break outcome,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    break Err(told(lang::fetching::the_fetch_ended_without_an_answer()));
                }
            }
            let received = u64::try_from(task.countOfBytesReceived()).unwrap_or(0);
            // The loader says -1, or 0, when the server has not said how much is coming.
            let expected = u64::try_from(task.countOfBytesExpectedToReceive())
                .ok()
                .filter(|expected| *expected > 0);
            progress(received, expected);
            if received > limits.bytes || expected.is_some_and(|expected| expected > limits.bytes) {
                task.cancel();
                break Err(told(&lang::fetching::it_is_larger_than_mb_the(
                    limits.bytes / (1024 * 1024),
                )));
            }
            // The loader has its own time limits; this one is in case it never answers.
            if started.elapsed() > Duration::from_secs_f64(limits.total + 10.0) {
                task.cancel();
                break Err(told(lang::fetching::the_server_took_too_long_to()));
            }
        };
        session.finishTasksAndInvalidate();

        let Answer {
            bytes,
            status,
            name: suggested,
            address: answered,
        } = outcome.map_err(|failure| failed(failure.detail))?;
        if let Some(status) = status
            && !(200..300).contains(&status)
        {
            return Err(failed(lang::fetching::the_server_answered(status)));
        }
        if bytes.is_empty() {
            return Err(failed(lang::fetching::the_server_sent_nothing().to_owned()));
        }
        if bytes.len() as u64 > limits.bytes {
            return Err(failed(lang::fetching::it_is_larger_than_mb_the(
                limits.bytes / (1024 * 1024),
            )));
        }
        let name = suggested
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| name_in(address));
        Ok(Fetched {
            bytes,
            name,
            address: answered.unwrap_or_else(|| address.to_owned()),
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
pub(crate) mod tests {
    use super::*;
    use crate::images::tests::PNG;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    /// A server on this machine that answers one request with `status`, `headers` and
    /// `body`, and says what it was asked.
    pub(crate) fn serve(
        status: &'static str,
        headers: &'static str,
        body: Vec<u8>,
    ) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut asked = Vec::new();
            let mut buffer = [0u8; 1024];
            while !asked.windows(4).any(|window| window == b"\r\n\r\n") {
                let read = stream.read(&mut buffer).unwrap();
                if read == 0 {
                    break;
                }
                asked.extend_from_slice(&buffer[..read]);
            }
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
            stream.flush().unwrap();
            String::from_utf8_lossy(&asked).into_owned()
        });
        (format!("http://127.0.0.1:{port}"), handle)
    }

    #[test]
    fn only_web_addresses_are_fetched() {
        assert_eq!(
            address("  https://example.com/a.png \n").unwrap(),
            "https://example.com/a.png"
        );
        assert!(address("HTTP://example.com/a.png").is_ok());
        for refused in [
            "",
            "   ",
            "example.com/a.png",
            "file:///etc/passwd",
            "ftp://example.com/a.png",
            "data:image/png;base64,AAAA",
            "https://",
            "https:///a.png",
            "https://example.com/a b.png",
        ] {
            assert!(address(refused).is_err(), "{refused}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn only_the_head_of_an_answer_is_waited_for() {
        let limits = Limits {
            bytes: 10,
            quiet: 5.0,
            total: 5.0,
        };
        let (address, asked) = serve("404 Not Found", "", vec![b'x'; 5000]);
        let reached = reach(&address, limits);
        assert!(matches!(reached, Reached::Answered { status: 404, .. }));
        assert!(asked.join().unwrap().starts_with("GET / "));
        assert_eq!(reach("http://no such", limits), Reached::Failed);
        // Nobody is listening there.
        assert_eq!(reach("http://127.0.0.1:1/", limits), Reached::Failed);
    }

    #[test]
    fn a_name_is_read_from_the_address() {
        assert_eq!(
            name_in("https://example.com/pictures/chart.png"),
            "chart.png"
        );
        assert_eq!(
            name_in("https://example.com/a/Team%20photo.jpg?size=large#top"),
            "Team photo.jpg"
        );
        assert_eq!(name_in("https://example.com/pictures/"), "pictures");
        assert_eq!(name_in("https://example.com"), "");
        assert_eq!(name_in("https://example.com/"), "");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_image_is_fetched_once_and_saved_into_assets() {
        let (base, server) = serve("200 OK", "Content-Type: image/png\r\n", PNG.to_vec());
        let folder = tempfile::tempdir().unwrap();
        let added = add_image(
            folder.path(),
            Date::new(2026, 12, 20).unwrap(),
            &format!("{base}/pictures/Team%20chart.png"),
        )
        .unwrap();
        assert_eq!(added.rel, Path::new("assets/2026/12/Team chart.png"));
        assert!(added.written);
        assert_eq!(
            std::fs::read(folder.path().join("assets/2026/12/Team chart.png")).unwrap(),
            PNG
        );
        // One request, for that path, carrying no cookie.
        let asked = server.join().unwrap();
        assert!(
            asked.starts_with("GET /pictures/Team%20chart.png HTTP/1.1"),
            "{asked}"
        );
        assert!(!asked.to_lowercase().contains("cookie:"), "{asked}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_page_that_is_not_an_image_is_refused_and_nothing_is_written() {
        let (base, server) = serve(
            "200 OK",
            "Content-Type: image/png\r\n",
            b"<html><body>Not a picture</body></html>".to_vec(),
        );
        let folder = tempfile::tempdir().unwrap();
        let error = add_image(
            folder.path(),
            Date::new(2026, 12, 20).unwrap(),
            &format!("{base}/chart.png"),
        )
        .unwrap_err();
        assert!(error.to_string().contains("not an image"), "{error}");
        assert!(!folder.path().join("assets").exists());
        server.join().unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_refusal_from_the_server_is_reported() {
        let (base, server) = serve("404 Not Found", "", b"gone".to_vec());
        let folder = tempfile::tempdir().unwrap();
        let error = add_image(
            folder.path(),
            Date::new(2026, 12, 20).unwrap(),
            &format!("{base}/chart.png"),
        )
        .unwrap_err();
        assert!(error.to_string().contains("404"), "{error}");
        assert!(!folder.path().join("assets").exists());
        server.join().unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_server_that_is_not_there_is_reported() {
        // Bind a port and let it go, so nothing is listening on it.
        let port = {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.local_addr().unwrap().port()
        };
        let error = image(&format!("http://127.0.0.1:{port}/a.png")).unwrap_err();
        assert!(matches!(error, Error::Fetch { .. }), "{error}");
    }
}
