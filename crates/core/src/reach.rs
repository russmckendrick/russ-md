//! Which saved links are dead (the plan, section 3.31, "Dead link checks").
//!
//! It happens when the user asks for it and at no other time. Each address is asked once,
//! with no cookies, and given up as soon as the server has said how it will answer: the
//! page itself is not fetched. A few sites are asked at once, and no site twice at once.
//!
//! A link is dead when the site says there is no such page, when there is no such site, or
//! when a page has become the site's front page. Anything else that is not an answer, such
//! as a refusal, a sign-in or a server that is down, says nothing about the page, and what
//! was known of it before stands.
//!
//! What was found is kept in `link-checks.json` in the folder the app keeps its state in,
//! by address, so that a link which is moved or renamed is still known to be dead.

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::clip::{self, Site};
use crate::dates::{self, Date};
use crate::fetch::{self, Limits, Reached};
use crate::library::SavedLink;
use crate::{Error, Result, lang, page};

const FILE_NAME: &str = "link-checks.json";

/// How many sites are asked at once, and how long one is left alone between two of its
/// addresses.
const AT_ONCE: usize = 6;
const BETWEEN: Duration = Duration::from_millis(500);

/// Only the head of an answer is waited for, so nothing is ever this large.
const ANSWER: Limits = Limits {
    bytes: u64::MAX,
    quiet: 15.0,
    total: 20.0,
};

/// Why a link is dead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Dead {
    /// The site says there is no such page.
    NoPage,
    /// There is no such site.
    NoSite,
    /// The page's address leads to the front page.
    FrontPage,
}

impl Dead {
    pub fn why(self) -> &'static str {
        match self {
            Dead::NoPage => lang::links::the_site_says_there_is_no(),
            Dead::NoSite => lang::links::the_site_was_not_found(),
            Dead::FrontPage => lang::links::the_address_now_leads_to_the(),
        }
    }
}

/// What asking an address said of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Here,
    Dead(Dead),
    /// It was refused, or nothing came in time.
    Unsure,
    /// This Mac is not connected, so there is no use in asking the rest.
    Offline,
}

/// What is asked about a link, or `None` if it never is: an address on this network, or one
/// that holds a key. A video's page answers whether or not the video is there, so its site
/// is asked for the video's title.
fn asked(address: &str) -> Option<String> {
    match clip::pasted(address) {
        Some(link) if link.site != Site::Web => Some(link.about()),
        _ => page::may_be_asked(address).then(|| address.to_owned()),
    }
}

/// Whether a link's address can be checked.
pub fn may_be_checked(address: &str) -> bool {
    asked(address).is_some()
}

/// The addresses of these links that can be checked, each once.
pub fn addresses(links: &[SavedLink]) -> Vec<String> {
    let here = links.iter().filter(|link| !link.cloud);
    let addresses = here.map(|link| link.page.address.clone());
    let mut all: Vec<String> = addresses
        .filter(|address| may_be_checked(address))
        .collect();
    all.sort();
    all.dedup();
    all
}

/// Asks for one address. Blocks, so it is called off the main thread.
pub fn ask(address: &str) -> Answer {
    match asked(address) {
        Some(asks) => judge(address, &asks, &fetch::reach(&asks, ANSWER)),
        None => Answer::Unsure,
    }
}

fn judge(address: &str, asks: &str, reached: &Reached) -> Answer {
    let is_video = address != asks;
    match reached {
        Reached::Answered {
            status: 404 | 410, ..
        } => Answer::Dead(Dead::NoPage),
        // How YouTube speaks of a video that has gone.
        Reached::Answered { status: 400, .. } if is_video => Answer::Dead(Dead::NoPage),
        Reached::Answered {
            status,
            address: at,
        } if (200..300).contains(status) => {
            if is_video {
                Answer::Here
            } else if page::is_sign_in(address, at) {
                Answer::Unsure
            } else if became_the_front_page(address, at) {
                Answer::Dead(Dead::FrontPage)
            } else {
                Answer::Here
            }
        }
        Reached::NoSite => Answer::Dead(Dead::NoSite),
        Reached::Offline => Answer::Offline,
        Reached::Answered { .. } | Reached::Failed => Answer::Unsure,
    }
}

/// The path of an address and what is after it, without the slashes at its ends.
fn path_of(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let rest = rest.split('#').next().unwrap_or_default();
    rest.find(['/', '?'])
        .map_or("", |at| rest[at..].trim_matches('/'))
}

/// Whether a page deep in a site sent the asker to the top of the same site. The first
/// level is left alone: `/en` and `/index.html` are front pages themselves.
fn became_the_front_page(address: &str, at: &str) -> bool {
    let same_site = page::host(address) == page::host(at);
    path_of(at).is_empty() && path_of(address).contains('/') && same_site
}

/// Checks `addresses`, telling `each` of every answer as it comes, from any thread. Stops
/// early when `stop` is set, or when an answer says this Mac is offline. Blocks until it
/// is done.
pub fn check(addresses: Vec<String>, stop: &AtomicBool, each: &(dyn Fn(String, Answer) + Sync)) {
    check_with(addresses, stop, BETWEEN, &ask, each);
}

struct Queue {
    /// The addresses of a site, and when it may be asked again. One that is being asked is
    /// not in the list.
    sites: VecDeque<(VecDeque<String>, Instant)>,
    asking: usize,
}

fn check_with(
    addresses: Vec<String>,
    stop: &AtomicBool,
    between: Duration,
    ask: &(dyn Fn(&str) -> Answer + Sync),
    each: &(dyn Fn(String, Answer) + Sync),
) {
    let now = Instant::now();
    let mut sites: BTreeMap<String, VecDeque<String>> = BTreeMap::new();
    for address in addresses {
        let site = page::host(&asked(&address).unwrap_or_default()).unwrap_or_default();
        sites.entry(site).or_default().push_back(address);
    }
    let queue = Mutex::new(Queue {
        sites: sites.into_values().map(|site| (site, now)).collect(),
        asking: 0,
    });
    let lock = || queue.lock().unwrap_or_else(PoisonError::into_inner);
    let work = || {
        while !stop.load(Ordering::Relaxed) {
            let next = {
                let mut queue = lock();
                let now = Instant::now();
                let ready = queue.sites.iter().position(|(_, from)| *from <= now);
                let next = ready.and_then(|at| queue.sites.remove(at));
                if next.is_none() && queue.sites.is_empty() && queue.asking == 0 {
                    return;
                }
                queue.asking += usize::from(next.is_some());
                next
            };
            let Some((mut site, _)) = next else {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            };
            if let Some(address) = site.pop_front() {
                let answer = ask(&address);
                if answer == Answer::Offline {
                    stop.store(true, Ordering::Relaxed);
                }
                each(address, answer);
            }
            let mut queue = lock();
            queue.asking -= 1;
            if !site.is_empty() {
                queue.sites.push_back((site, Instant::now() + between));
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(work);
        }
    });
}

/// The answers of a check so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub done: usize,
    pub dead: usize,
    pub unsure: usize,
    pub offline: bool,
    answers: Vec<(String, Option<Dead>)>,
}

impl Tally {
    pub fn add(&mut self, address: String, answer: Answer) {
        self.done += 1;
        match answer {
            Answer::Here => self.answers.push((address, None)),
            Answer::Dead(dead) => {
                self.dead += 1;
                self.answers.push((address, Some(dead)));
            }
            Answer::Unsure => self.unsure += 1,
            Answer::Offline => self.offline = true,
        }
    }

    /// How a check of `total` addresses went, with this many of the saved links dead now.
    pub fn how_it_went(&self, total: usize, dead_links: usize) -> String {
        if self.is_cut_off() {
            return lang::links::nothing_could_be_reached_check_your().to_owned();
        }
        if total == 1 {
            return match (self.unsure, self.dead) {
                (0, 0) => lang::links::the_page_is_there(),
                (0, _) => lang::links::that_link_is_dead(),
                _ => lang::links::the_site_did_not_say_whether(),
            }
            .to_owned();
        }
        let mut said = match dead_links {
            0 => lang::links::no_dead_links().to_owned(),
            dead => lang::links::dead_links_count(dead),
        };
        if self.unsure > 0 {
            said.push_str(&lang::links::did_not_say(self.unsure));
        }
        if self.done < total {
            said.push_str(&lang::links::not_checked(total - self.done));
        }
        said
    }

    /// Whether nothing at all could be reached, which says more of the connection than of
    /// the sites.
    pub fn is_cut_off(&self) -> bool {
        let reached = |dead: &Option<Dead>| *dead != Some(Dead::NoSite);
        self.offline || (self.answers.len() > 1 && !self.answers.iter().any(|(_, d)| reached(d)))
    }
}

/// What the last checks found.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Checks {
    /// Why, and the day as the name of its daily note.
    dead: BTreeMap<String, (Dead, String)>,
}

impl Checks {
    pub fn file(dir: &Path) -> PathBuf {
        dir.join(FILE_NAME)
    }

    /// Reads them from `dir`. A missing file gives none and is not an error.
    pub fn load(dir: &Path) -> Result<Checks> {
        let path = Checks::file(dir);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Checks::default()),
            Err(error) => return Err(Error::io(lang::doing::to_read(), &path, error)),
        };
        serde_json::from_str(&text).map_err(|error| Error::Format {
            what: lang::links::the_list_of_dead_links(),
            path,
            detail: error.to_string(),
        })
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
        let path = Checks::file(dir);
        let mut text = serde_json::to_string_pretty(self).map_err(|error| Error::Format {
            what: lang::links::the_list_of_dead_links(),
            path: path.clone(),
            detail: error.to_string(),
        })?;
        text.push('\n');
        crate::fs::write_atomic(&path, text.as_bytes())
    }

    /// Why the link to `address` is dead, and the day it was found to be.
    pub fn dead(&self, address: &str) -> Option<(Dead, Date)> {
        let (dead, day) = self.dead.get(address)?;
        Some((*dead, dates::parse_daily_stem(day)?))
    }

    /// How many of these links are dead.
    pub fn count(&self, links: &[SavedLink]) -> usize {
        let is_dead = |link: &&SavedLink| self.dead(&link.page.address).is_some();
        links.iter().filter(is_dead).count()
    }

    /// Takes in the answers of a check, and drops what is known of addresses that `kept`
    /// says are no longer saved. An address that was dead before keeps its day.
    pub fn take(&mut self, tally: &Tally, today: Date, kept: impl Fn(&str) -> bool) {
        if !tally.is_cut_off() {
            for (address, dead) in &tally.answers {
                match dead {
                    Some(dead) => {
                        let known = self.dead.get(address).map(|(_, day)| day.clone());
                        let day = known.unwrap_or_else(|| dates::daily_stem(today));
                        self.dead.insert(address.clone(), (*dead, day));
                    }
                    None => {
                        self.dead.remove(address);
                    }
                }
            }
        }
        self.dead.retain(|address, _| kept(address));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    const TODAY: Date = Date::constant(2026, 12, 25);

    fn answered(status: i64, address: &str) -> Reached {
        Reached::Answered {
            status,
            address: address.to_owned(),
        }
    }

    #[test]
    fn only_a_page_that_has_gone_is_dead() {
        let page = "https://www.example.com/posts/one?a=b";
        let of = |reached: Reached| judge(page, page, &reached);
        assert_eq!(of(answered(200, page)), Answer::Here);
        assert_eq!(of(answered(404, page)), Answer::Dead(Dead::NoPage));
        assert_eq!(of(answered(410, page)), Answer::Dead(Dead::NoPage));
        assert_eq!(of(Reached::NoSite), Answer::Dead(Dead::NoSite));
        assert_eq!(of(Reached::Offline), Answer::Offline);
        for status in [400, 401, 403, 429, 500, 503] {
            assert_eq!(of(answered(status, page)), Answer::Unsure, "{status}");
        }
        assert_eq!(of(Reached::Failed), Answer::Unsure);
        // Sent somewhere else.
        let front = Answer::Dead(Dead::FrontPage);
        assert_eq!(of(answered(200, "https://example.com/")), front);
        assert_eq!(of(answered(200, "https://example.com/one")), Answer::Here);
        assert_eq!(of(answered(200, "https://other.example/")), Answer::Here);
        let top = "https://example.com/en";
        let home = answered(200, "https://example.com");
        assert_eq!(judge(top, top, &home), Answer::Here);
    }

    #[test]
    fn some_addresses_are_never_asked() {
        assert!(may_be_checked("https://example.com/a"));
        for address in [
            "http://192.168.1.4/a",
            "http://nas.local/a",
            "http://localhost:3000/",
            "https://example.com/reset?token=8f7d6a5b4c3d2e1f0a9b",
        ] {
            assert!(!may_be_checked(address), "{address}");
        }
        let video = "https://www.youtube.com/watch?v=jNQXAC9IVRw";
        assert!(asked(video).unwrap().contains("/oembed?"));
        let asks = asked(video).unwrap();
        assert_eq!(
            judge(video, &asks, &answered(400, &asks)),
            Answer::Dead(Dead::NoPage)
        );
        assert_eq!(judge(video, &asks, &answered(200, &asks)), Answer::Here);
    }

    #[test]
    fn no_site_is_asked_twice_at_once() {
        let addresses: Vec<String> = (0..24)
            .map(|at| format!("https://site{}.example/{at}", at % 4))
            .collect();
        let asking = Mutex::new(Vec::<String>::new());
        let most = Mutex::new(0);
        let seen = Mutex::new(Vec::new());
        let ask = |address: &str| {
            let host = page::host(address).unwrap();
            {
                let mut asking = asking.lock().unwrap();
                assert!(!asking.contains(&host));
                asking.push(host.clone());
                let mut most = most.lock().unwrap();
                *most = asking.len().max(*most);
            }
            std::thread::sleep(Duration::from_millis(3));
            asking.lock().unwrap().retain(|other| *other != host);
            Answer::Here
        };
        let each = |address: String, _| seen.lock().unwrap().push(address);
        let stop = AtomicBool::new(false);
        let pause = Duration::from_millis(1);
        check_with(addresses.clone(), &stop, pause, &ask, &each);
        let mut seen = seen.into_inner().unwrap();
        seen.sort();
        let mut wanted = addresses;
        wanted.sort();
        assert_eq!(seen, wanted);
        assert!(most.into_inner().unwrap() > 1);
    }

    #[test]
    fn being_offline_ends_a_check_and_marks_nothing() {
        let addresses: Vec<String> = (0..200)
            .map(|at| format!("https://site{at}.example/"))
            .collect();
        let tally = Mutex::new(Tally::default());
        let each = |address, answer| tally.lock().unwrap().add(address, answer);
        let stop = AtomicBool::new(false);
        check_with(addresses, &stop, BETWEEN, &|_| Answer::Offline, &each);
        let tally = tally.into_inner().unwrap();
        assert!(tally.done <= AT_ONCE && tally.is_cut_off());

        // Nor does finding no site at all, which is what a broken connection can look like.
        let mut nothing = Tally::default();
        nothing.add("https://a.example/".into(), Answer::Dead(Dead::NoSite));
        assert!(!nothing.is_cut_off());
        nothing.add("https://b.example/".into(), Answer::Dead(Dead::NoSite));
        assert!(nothing.is_cut_off());
        let mut checks = Checks::default();
        checks.take(&nothing, TODAY, |_| true);
        assert_eq!(checks, Checks::default());
        nothing.add("https://c.example/".into(), Answer::Here);
        checks.take(&nothing, TODAY, |_| true);
        assert_eq!(checks.dead.len(), 2);
    }

    #[test]
    fn what_was_found_is_kept_until_the_page_is_back() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Checks::load(dir.path()).unwrap(), Checks::default());
        let (a, b) = ("https://a.example/x/y", "https://b.example/x/y");
        let mut first = Tally::default();
        first.add(a.into(), Answer::Dead(Dead::NoPage));
        first.add(b.into(), Answer::Dead(Dead::FrontPage));
        let mut checks = Checks::default();
        checks.take(&first, TODAY, |_| true);
        checks.save(dir.path()).unwrap();
        let mut checks = Checks::load(dir.path()).unwrap();
        assert_eq!(checks.dead(a), Some((Dead::NoPage, TODAY)));

        let later = dates::add_days(TODAY, 1);
        let mut second = Tally::default();
        second.add(a.into(), Answer::Unsure);
        second.add(b.into(), Answer::Dead(Dead::NoPage));
        checks.take(&second, later, |_| true);
        assert_eq!(checks.dead(a), Some((Dead::NoPage, TODAY)));
        assert_eq!(checks.dead(b), Some((Dead::NoPage, TODAY)));
        let mut third = Tally::default();
        third.add(a.into(), Answer::Here);
        checks.take(&third, later, |address| address != b);
        assert_eq!(checks, Checks::default());
    }
}
