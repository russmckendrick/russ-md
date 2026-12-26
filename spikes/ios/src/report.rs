//! What the spike found, for the screen as well as for standard error: on a phone that is not
//! joined to Xcode there is nowhere else to read it.

use std::sync::Mutex;

static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn add(line: String) {
    eprintln!("{line}");
    if let Ok(mut lines) = LINES.lock() {
        lines.push(line);
    }
}

pub fn lines() -> Vec<String> {
    LINES.lock().map(|lines| lines.clone()).unwrap_or_default()
}

/// Says a line on standard error and keeps it for the report.
macro_rules! tell {
    ($($said:tt)*) => { $crate::report::add(format!($($said)*)) };
}
pub(crate) use tell;
