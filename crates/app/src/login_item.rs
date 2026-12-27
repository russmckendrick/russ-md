//! Opening Russ.MD at login (the plan, sections 3.3 and 3.12).
//!
//! The system keeps the list of what opens at login, through `SMAppService.mainApp`
//! (the ServiceManagement framework, macOS 13 and later; Apple's documentation for
//! `SMAppService`, `mainApp`, `register()`, `unregister()` and `status`). There is no
//! setting of the app's own behind the switch in Settings: the state shown is the one the
//! system reports, read when Settings opens, when its window comes forward, and after
//! every change, because the user can change it in System Settings → General → Login
//! Items without the app hearing of it.
//!
//! Only an installed copy registers itself: a release build running from an app bundle.
//! A development build, and a program run from a build folder, never asks the system for
//! anything here; its switch is drawn as unavailable and says why. Nor does a bundle that
//! macOS is running from a temporary copy (App Translocation), as it does for an app
//! opened from its disk image or from Downloads before it has been moved: the copy is
//! gone by the next login, so the switch is unavailable and asks for the app to be moved
//! to Applications. The framework also wants the app to be code signed.
//!
//! A build with the `driver` feature can be given a stand-in for the system with
//! `RUSSMD_DRIVER_LOGIN`, set to `off`, `on`, `approval`, `refuse` or `translocated`, so
//! that the row can be looked at in each state without registering anything on the Mac
//! it is run on. `refuse` starts off and fails every change; `translocated` is a copy run
//! from a temporary place. The stand-in is not in a build without
//! the feature.

use gpui_kit::{App, AppContext, BorrowAppContext, Global, SharedString, Task};
use russmd_core::lang;
use russmd_core::login::{self, LoginItem};

/// What Settings shows of opening at login.
pub struct LoginState {
    /// What the system last said.
    pub item: LoginItem,
    /// Why the last change was not made, in the system's words.
    pub problem: Option<SharedString>,
    /// The question or the change in progress. The next waits for it.
    working: Option<Task<()>>,
}

impl Global for LoginState {}

impl LoginState {
    pub fn global(cx: &App) -> &LoginState {
        cx.global::<LoginState>()
    }
}

/// Sets up the state. Nothing is asked of the system until Settings is opened.
pub fn init(cx: &mut App) {
    cx.set_global(LoginState {
        item: unavailable().unwrap_or(LoginItem::Off),
        problem: None,
        working: None,
    });
}

/// Asks the system again, off the main thread, and redraws if the answer has changed.
pub fn refresh(cx: &mut App) {
    run(None, cx);
}

/// Registers the app to open at login, or takes it off the list, and then shows what the
/// system says: that, and not what was asked for, is what the switch shows.
pub fn set(on: bool, cx: &mut App) {
    run(Some(on), cx);
}

/// Opens System Settings at Login Items, where a registration is allowed or refused.
pub fn open_system_settings() {
    if stand_in::get().is_none() && unavailable().is_none() {
        system::open_login_items();
    }
}

fn run(change: Option<bool>, cx: &mut App) {
    let before = cx.global_mut::<LoginState>().working.take();
    let asked = cx.background_spawn(async move {
        if let Some(before) = before {
            before.await;
        }
        let problem = match change {
            Some(on) => change_to(on).err(),
            None => None,
        };
        (read(), problem, change.is_some())
    });
    let working = cx.spawn(async move |cx| {
        let (item, problem, changed) = asked.await;
        cx.update(|cx| {
            cx.update_global::<LoginState, _>(|state, _| {
                // The system has the last word: if it now says what was asked for, the
                // change was made, whatever the call said (it calls a registration that
                // is already there an error).
                let made = !changed || problem.is_none();
                if state.item != item || changed || state.problem.is_some() {
                    state.item = item;
                    state.problem = if made { None } else { problem.map(Into::into) };
                }
            });
        });
    });
    cx.global_mut::<LoginState>().working = Some(working);
}

/// Why this copy of the program may not register itself, or `None` when it may: a
/// release build in an app bundle that macOS is not running from a temporary copy.
fn unavailable() -> Option<LoginItem> {
    if stand_in::get().is_some() {
        return None;
    }
    if cfg!(debug_assertions) {
        return Some(LoginItem::NotInstalled);
    }
    match std::env::current_exe() {
        Ok(executable) => login::unavailable(&executable),
        Err(_) => Some(LoginItem::NotInstalled),
    }
}

fn read() -> LoginItem {
    if let Some(item) = stand_in::get() {
        return item;
    }
    if let Some(item) = unavailable() {
        return item;
    }
    LoginItem::from_status(system::status())
}

/// Makes the change. The error is the system's own description, and is only shown if the
/// system does not then report the state that was asked for.
fn change_to(on: bool) -> Result<(), String> {
    if let Some(result) = stand_in::set(on) {
        return result;
    }
    if unavailable().is_some() {
        return Err(lang::settings::this_copy_of_russ_md_cannot().to_owned());
    }
    let result = system::register(on);
    match result {
        Err(_) if LoginItem::from_status(system::status()).registered() == on => Ok(()),
        other => other,
    }
}

/// The calls into ServiceManagement. Nothing else in the app speaks to it.
mod system {
    use objc2_service_management::SMAppService;

    /// The framework's status for the main app, as its number.
    #[allow(unsafe_code)]
    pub fn status() -> i64 {
        // SAFETY: a class method and a property read on an object the framework hands
        // out for the purpose; neither takes anything from us. Reading the status
        // registers nothing.
        let status = unsafe { SMAppService::mainAppService().status() };
        status.0 as i64
    }

    #[allow(unsafe_code)]
    pub fn register(on: bool) -> Result<(), String> {
        // SAFETY: as above; the framework returns its error as an object we own.
        let result = unsafe {
            let service = SMAppService::mainAppService();
            if on {
                service.registerAndReturnError()
            } else {
                service.unregisterAndReturnError()
            }
        };
        result.map_err(|error| error.localizedDescription().to_string())
    }

    #[allow(unsafe_code)]
    pub fn open_login_items() {
        // SAFETY: a class method with no arguments.
        unsafe { SMAppService::openSystemSettingsLoginItems() }
    }

    #[cfg(test)]
    mod tests {
        /// The one call that can be tried on a Mac the app must not be registered on:
        /// the status is read and nothing is changed. It also checks that the framework
        /// is linked and the binding's types agree with it, which a debug build verifies
        /// on every message it sends.
        #[test]
        fn the_status_can_be_read_without_registering_anything() {
            let before = super::status();
            println!("SMAppService.mainApp.status for this test program: {before}");
            assert!((0..=3).contains(&before), "an unknown status: {before}");
            assert_eq!(super::status(), before);
        }
    }
}

#[cfg(feature = "driver")]
mod stand_in {
    use std::sync::Mutex;

    use russmd_core::login::LoginItem;

    static STATE: Mutex<Option<LoginItem>> = Mutex::new(None);

    fn named() -> Option<String> {
        std::env::var("RUSSMD_DRIVER_LOGIN").ok()
    }

    pub fn get() -> Option<LoginItem> {
        let start = match named()?.as_str() {
            "on" => LoginItem::On,
            "approval" => LoginItem::NeedsApproval,
            "translocated" => LoginItem::Translocated,
            _ => LoginItem::Off,
        };
        let mut state = STATE.lock().ok()?;
        Some(*state.get_or_insert(start))
    }

    pub fn set(on: bool) -> Option<Result<(), String>> {
        let named = named()?;
        if named == "refuse" || named == "translocated" {
            return Some(Err(
                "The operation couldn’t be completed. Operation not permitted".to_owned(),
            ));
        }
        let mut state = STATE.lock().ok()?;
        *state = Some(if on { LoginItem::On } else { LoginItem::Off });
        Some(Ok(()))
    }
}

#[cfg(not(feature = "driver"))]
mod stand_in {
    use russmd_core::login::LoginItem;

    pub fn get() -> Option<LoginItem> {
        None
    }

    pub fn set(_: bool) -> Option<Result<(), String>> {
        None
    }
}
