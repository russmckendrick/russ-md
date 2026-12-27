//! Finding dead links (the plan, section 3.31, "Dead link checks"): the check the user
//! asks for, how far it is, and what it found. `core::reach` does the asking.

use russmd_core::lang;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gpui_kit::{
    AppContext, Context, IntoElement, ParentElement, SharedString, Styled, Window, div, px,
};
use russmd_core::dates::{self, Date};
use russmd_core::library::SavedLink;
use russmd_core::link::Place;
use russmd_core::reach::{self, Checks, Dead, Tally};
use russmd_core::theme::Status;

use super::Saved;
use crate::actions::{CheckLink, CheckLinks, StopCheckingLinks};
use crate::session::Session;
use crate::settings_window::button;
use crate::theme::Palette;
use crate::workspace::Workspace;

/// How often the page says how far a check is.
const LOOK: Duration = Duration::from_millis(200);

#[derive(Default)]
pub(super) struct Checking {
    checks: Checks,
    run: Option<Run>,
    /// How the last check went, in the place of the count until the page shows another.
    pub(super) said: Option<SharedString>,
}

struct Run {
    stop: Arc<AtomicBool>,
    tally: Arc<Mutex<Tally>>,
    total: usize,
}

/// A window that is closed takes its check with it.
impl Drop for Run {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Run {
    fn tally(&self) -> Tally {
        let tally = self.tally.lock();
        tally.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Saved {
    /// Reads what the last checks found.
    pub(super) fn begin_checks(cx: &mut Context<Workspace>) {
        let dir = Session::global(cx).data_dir.clone();
        let read = cx.background_spawn(async move { Checks::load(&dir) });
        cx.spawn(async move |this, cx| {
            let found = read.await;
            let _ = this.update(cx, |this, cx| {
                match found {
                    Ok(checks) => this.saved.checking.checks = checks,
                    Err(error) => eprintln!("russmd: {error}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn is_checking(&self) -> bool {
        self.checking.run.is_some()
    }

    /// Why a link is dead, and since what day it has been known to be.
    pub(super) fn dead(&self, link: &SavedLink) -> Option<(Dead, Date)> {
        self.checking.checks.dead(&link.page.address)
    }
}

impl Workspace {
    pub(super) fn dead_links(&self) -> usize {
        let links = self.library.links.iter();
        links.filter(|link| self.saved.dead(link).is_some()).count()
    }

    pub(in crate::workspace) fn check_links(
        &mut self,
        _: &CheckLinks,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.shows_links() {
            self.show_links_page(Place::All, window, cx);
        } else {
            // The header, which says how the check goes, is not over a page being read.
            self.close_page(window, cx);
        }
        let links = self.library.links.iter().filter(|link| !link.cloud);
        let mut addresses: Vec<String> = links
            .map(|link| link.page.address.clone())
            .filter(|address| reach::may_be_checked(address))
            .collect();
        addresses.sort();
        addresses.dedup();
        if addresses.is_empty() {
            self.saved.checking.said = Some(lang::links::there_is_no_link_to_check().into());
            cx.notify();
        } else {
            self.begin_check(addresses, window, cx);
        }
    }

    pub(in crate::workspace) fn check_link(
        &mut self,
        action: &CheckLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(link) = self.library.link_at(&action.link)
            && reach::may_be_checked(&link.page.address)
        {
            self.begin_check(vec![link.page.address.clone()], window, cx);
        }
    }

    pub(in crate::workspace) fn stop_checking_links(
        &mut self,
        _: &StopCheckingLinks,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        // The check ends by itself once those being asked have answered.
        if let Some(run) = &self.saved.checking.run {
            run.stop.store(true, Ordering::Relaxed);
        }
    }

    fn begin_check(&mut self, addresses: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.saved.is_checking() {
            return;
        }
        let run = Run {
            stop: Arc::default(),
            tally: Arc::default(),
            total: addresses.len(),
        };
        let (stop, tally) = (run.stop.clone(), run.tally.clone());
        self.saved.checking.said = None;
        self.saved.checking.run = Some(run);
        let done = Arc::new(AtomicBool::new(false));
        let ended = done.clone();
        // It spends its time waiting, so it has a thread of its own and takes none of
        // those the app's other work is done on.
        let started = std::thread::Builder::new()
            .name("link checks".to_owned())
            .spawn(move || {
                reach::check(addresses, &stop, &|address, answer| {
                    let mut tally = tally.lock().unwrap_or_else(PoisonError::into_inner);
                    tally.add(address, answer);
                });
                ended.store(true, Ordering::Release);
            });
        if let Err(error) = started {
            self.saved.checking.run = None;
            self.saved.checking.said = Some(lang::links::the_check_could_not_begin(&error).into());
            cx.notify();
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK).await;
                let over = done.load(Ordering::Acquire);
                let there = this.update_in(cx, |this, window, cx| {
                    if over {
                        this.end_check(window, cx);
                    }
                    cx.notify();
                });
                if over || there.is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn end_check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = self.saved.checking.run.take() else {
            return;
        };
        let tally = run.tally();
        let today = Session::global(cx).clock.today();
        let links = &self.library.links;
        let checks = &mut self.saved.checking.checks;
        let before = checks.clone();
        checks.take(&tally, today, |address| {
            links.iter().any(|link| link.page.address == address)
        });
        if *checks != before {
            let (checks, dir) = (checks.clone(), Session::global(cx).data_dir.clone());
            cx.background_spawn(async move {
                if let Err(error) = checks.save(&dir) {
                    eprintln!("russmd: {error}");
                }
            })
            .detach();
        }
        self.saved.checking.said = Some(self.how_it_went(&run, &tally).into());
        self.refresh_links(window, cx);
    }

    fn how_it_went(&self, run: &Run, tally: &Tally) -> String {
        if tally.is_cut_off() {
            return lang::links::nothing_could_be_reached_check_your().to_owned();
        }
        if run.total == 1 {
            return match (tally.unsure, tally.dead) {
                (0, 0) => lang::links::the_page_is_there(),
                (0, _) => lang::links::that_link_is_dead(),
                _ => lang::links::the_site_did_not_say_whether(),
            }
            .to_owned();
        }
        let mut said = match self.dead_links() {
            0 => lang::links::no_dead_links().to_owned(),
            dead => lang::links::dead_links_count(dead),
        };
        if tally.unsure > 0 {
            said.push_str(&lang::links::did_not_say(tally.unsure));
        }
        if tally.done < run.total {
            said.push_str(&lang::links::not_checked(run.total - tally.done));
        }
        said
    }

    /// What the header says in the place of the count, and Stop while there is something
    /// to stop.
    pub(super) fn render_checking(&self, palette: &Palette) -> Option<impl IntoElement + use<>> {
        let checking = &self.saved.checking;
        let (said, stop) = match &checking.run {
            Some(run) => {
                let said = match run.total {
                    1 => lang::links::checking().to_owned(),
                    total => lang::links::checking_of(run.tally().done, total),
                };
                (said.into(), run.total > 1)
            }
            None => (checking.said.clone()?, false),
        };
        Some(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(10.))
                .child(div().min_w_0().truncate().child(said))
                .children(stop.then(|| {
                    button(
                        "stop-checking",
                        lang::links::stop(),
                        Some(Box::new(StopCheckingLinks)),
                        palette,
                    )
                })),
        )
    }

    /// The day a link was saved, or that it is dead.
    pub(super) fn day_or_dead(
        &self,
        link: &SavedLink,
        today: Date,
        palette: &Palette,
    ) -> gpui_kit::Div {
        match self.saved.dead(link) {
            Some(_) => div()
                .text_color(palette.status(Status::Warning).mark)
                .child(lang::links::dead_link()),
            None => div().child(Self::day_of(link, today)),
        }
    }

    /// In the details of a dead link: why it is one.
    pub(super) fn render_dead(
        &self,
        link: &SavedLink,
        palette: &Palette,
    ) -> Option<impl IntoElement + use<>> {
        let (dead, day) = self.saved.dead(link)?;
        let tint = palette.status(Status::Warning);
        let about = if link.page.minutes.is_some() {
            lang::links::its_text_is_saved_so_you()
        } else {
            ""
        };
        let check = CheckLink {
            link: link.rel.clone(),
        };
        Some(
            div()
                .mt(px(10.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(8.))
                .bg(tint.wash)
                .text_size(px(12.))
                .line_height(px(17.))
                .child(lang::links::known_since(
                    about,
                    dates::long_date(day),
                    dead.why(),
                ))
                .child(div().mt(px(6.)).flex().child(button(
                    "check-again",
                    lang::links::check_again(),
                    (!self.saved.is_checking()).then(|| Box::new(check) as _),
                    palette,
                ))),
        )
    }
}
