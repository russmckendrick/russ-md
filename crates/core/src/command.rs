//! The `russmd` command: whether a terminal can find it, and putting it where one can
//! (the plan, section 3.30).
//!
//! The program is `russmd-cli`, beside the app's own in the bundle. A terminal finds it by
//! a link named `russmd` in a folder it looks in. Homebrew makes that link in its own
//! folder. For a copy installed by hand the app makes one in `/usr/local/bin`, which every
//! shell on macOS looks in and only an administrator can write to, so macOS asks for a
//! password. Nothing that is there already is replaced, unless it is a link to a copy of
//! this program.

use crate::lang;
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The program's file, beside the app's own.
pub const PROGRAM: &str = "russmd-cli";
/// What a person types.
pub const NAME: &str = "russmd";

/// The folders a link can be in.
#[derive(Clone, Debug)]
pub struct Folders {
    /// Homebrew's, which the app only reads.
    pub homebrew: PathBuf,
    /// The one the app makes its link in.
    pub own: PathBuf,
}

impl Default for Folders {
    fn default() -> Self {
        Folders {
            homebrew: PathBuf::from("/opt/homebrew/bin"),
            own: PathBuf::from("/usr/local/bin"),
        }
    }
}

/// Whether typing the command's name would run it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    /// There is none, or one the app may replace: to another copy, or to one that has gone.
    Missing,
    /// The app's own link, to this copy.
    Here,
    /// Homebrew's link.
    Homebrew,
    /// Something else has the name, at this path, and is left alone.
    Taken(PathBuf),
}

/// The program beside the app's own, or `None` when it is not there.
pub fn beside(app: &Path) -> Option<PathBuf> {
    let program = app.parent()?.join(PROGRAM);
    program.is_file().then_some(program)
}

/// Whether what is at `at` is a link to a copy of the program, there or gone.
fn is_ours(at: &Path) -> bool {
    std::fs::read_link(at).is_ok_and(|to| to.file_name() == Some(OsStr::new(PROGRAM)))
}

/// Looks for the command. `program` is the one a link should lead to.
pub fn find(program: &Path, folders: &Folders) -> Link {
    let brewed = folders.homebrew.join(NAME);
    if brewed.symlink_metadata().is_ok() {
        if !is_ours(&brewed) {
            return Link::Taken(brewed);
        }
        // A link Homebrew left behind to a copy that has gone runs nothing.
        if brewed.exists() {
            return Link::Homebrew;
        }
    }
    let own = folders.own.join(NAME);
    if own.symlink_metadata().is_err() {
        return Link::Missing;
    }
    if !is_ours(&own) {
        return Link::Taken(own);
    }
    match (own.canonicalize(), program.canonicalize()) {
        (Ok(to), Ok(program)) if to == program => Link::Here,
        _ => Link::Missing,
    }
}

/// Why the link was not made or taken away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The user closed the box that asks for a password.
    Cancelled,
    Because(String),
}

impl From<io::Error> for Refused {
    fn from(problem: io::Error) -> Self {
        Refused::Because(problem.to_string())
    }
}

/// Makes the link, asking macOS for an administrator if the folder needs one and
/// `may_ask` allows it. Call it off the main thread: it waits for the answer.
pub fn install(program: &Path, folders: &Folders, may_ask: bool) -> Result<(), Refused> {
    match find(program, folders) {
        Link::Here | Link::Homebrew => return Ok(()),
        Link::Taken(at) => return Err(taken(&at)),
        Link::Missing => {}
    }
    match link(program, &folders.own) {
        Err(problem) if may_ask && needs_administrator(&problem) => as_administrator(
            INSTALL,
            lang::terminal_command::put_the_russmd_command_in_place(),
            folders,
            program,
        ),
        other => Ok(other?),
    }
}

/// Takes the app's own link away. Homebrew's is Homebrew's to remove.
pub fn remove(program: &Path, folders: &Folders, may_ask: bool) -> Result<(), Refused> {
    let own = folders.own.join(NAME);
    if own.symlink_metadata().is_err() {
        return Ok(());
    }
    if !is_ours(&own) {
        return Err(taken(&own));
    }
    match std::fs::remove_file(&own) {
        Err(problem) if may_ask && needs_administrator(&problem) => as_administrator(
            REMOVE,
            lang::terminal_command::take_the_russmd_command_away(),
            folders,
            program,
        ),
        other => Ok(other?),
    }
}

fn taken(at: &Path) -> Refused {
    Refused::Because(lang::terminal_command::there_is_something_else_called_at(
        at.display(),
        NAME,
    ))
}

/// `/usr/local/bin` is not there on a new Mac, and only an administrator can make it.
fn needs_administrator(problem: &io::Error) -> bool {
    matches!(
        problem.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::NotFound
    )
}

/// Makes the link under another name and renames it, so that there is always one or the
/// other.
fn link(program: &Path, folder: &Path) -> io::Result<()> {
    let new = folder.join(format!(".{NAME}-{}", std::process::id()));
    std::os::unix::fs::symlink(program, &new)?;
    std::fs::rename(&new, folder.join(NAME)).inspect_err(|_| {
        let _ = std::fs::remove_file(&new);
    })
}

// What an administrator runs. The two paths are given to the script as arguments and
// quoted by `quoted form of`, so nothing in them is read as a command. Each looks again at
// what is there, since time has passed while the password was typed.
const INSTALL: &str = r#""umask 022; /bin/mkdir -p " & d & " && { [ -L " & d & "/russmd ] || [ ! -e " & d & "/russmd ]; } && /bin/ln -sfn " & p & " " & d & "/russmd""#;
const REMOVE: &str = r#""[ -L " & d & "/russmd ] && /bin/rm " & d & "/russmd""#;

/// The AppleScript that runs `shell`, which is one of the two above.
fn script(shell: &str, with: &str) -> String {
    format!(
        "on run argv\n\
         set d to quoted form of item 1 of argv\n\
         set p to quoted form of item 2 of argv\n\
         do shell script {shell}{with}\n\
         end run"
    )
}

fn as_administrator(
    shell: &str,
    why: &str,
    folders: &Folders,
    program: &Path,
) -> Result<(), Refused> {
    let with = format!(
        " with prompt \"{}\" with administrator privileges",
        lang::terminal_command::russ_md_wants_to(why)
    );
    run(&script(shell, &with), &folders.own, program)
}

fn run(script: &str, folder: &Path, program: &Path) -> Result<(), Refused> {
    let ran = Command::new("/usr/bin/osascript")
        .args(["-e", script])
        .arg(folder)
        .arg(program)
        .output()?;
    if ran.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&ran.stderr);
    // The number AppleScript gives for a box that was cancelled.
    if said.contains("(-128)") {
        return Err(Refused::Cancelled);
    }
    Err(Refused::Because(
        lang::terminal_command::macos_did_not_allow_it_or().to_owned(),
    ))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::*;

    /// A bundle's program and the two folders, under a name with what a shell would act on.
    fn set_up() -> (tempfile::TempDir, PathBuf, Folders) {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("it's a \"$(touch nasty)\" folder");
        let macos = base.join("Russ.MD.app/Contents/MacOS");
        let folders = Folders {
            homebrew: base.join("brew"),
            own: base.join("own"),
        };
        for folder in [&macos, &folders.homebrew, &folders.own] {
            fs::create_dir_all(folder).unwrap();
        }
        let program = macos.join(PROGRAM);
        fs::write(&program, "").unwrap();
        (temp, program, folders)
    }

    #[test]
    fn the_link_is_made_found_and_taken_away() {
        let (_temp, program, folders) = set_up();
        assert_eq!(beside(&program.with_file_name(NAME)), Some(program.clone()));
        assert_eq!(find(&program, &folders), Link::Missing);
        install(&program, &folders, false).unwrap();
        assert_eq!(find(&program, &folders), Link::Here);
        assert_eq!(fs::read_dir(&folders.own).unwrap().count(), 1);
        install(&program, &folders, false).unwrap();
        remove(&program, &folders, false).unwrap();
        assert_eq!(find(&program, &folders), Link::Missing);
        remove(&program, &folders, false).unwrap();
        assert!(program.is_file());
    }

    #[test]
    fn a_link_to_a_copy_that_has_gone_is_replaced() {
        let (_temp, program, folders) = set_up();
        let own = folders.own.join(NAME);
        symlink("/Volumes/Gone/Russ.MD.app/Contents/MacOS/russmd-cli", &own).unwrap();
        assert_eq!(find(&program, &folders), Link::Missing);
        install(&program, &folders, false).unwrap();
        assert_eq!(fs::read_link(&own).unwrap(), program);
    }

    #[test]
    fn homebrew_s_link_is_enough() {
        let (_temp, program, folders) = set_up();
        symlink(&program, folders.homebrew.join(NAME)).unwrap();
        assert_eq!(find(&program, &folders), Link::Homebrew);
        install(&program, &folders, false).unwrap();
        assert!(!folders.own.join(NAME).exists());
        // One left behind to nothing does not count.
        fs::remove_file(&program).unwrap();
        assert_eq!(find(&program, &folders), Link::Missing);
    }

    #[test]
    fn something_else_with_the_name_is_left_alone() {
        let (_temp, program, folders) = set_up();
        let own = folders.own.join(NAME);
        fs::write(&own, "someone else's").unwrap();
        assert_eq!(find(&program, &folders), Link::Taken(own.clone()));
        assert!(install(&program, &folders, false).is_err());
        assert!(remove(&program, &folders, false).is_err());
        assert_eq!(fs::read_to_string(&own).unwrap(), "someone else's");

        fs::remove_file(&own).unwrap();
        symlink("/usr/bin/true", &own).unwrap();
        assert_eq!(find(&program, &folders), Link::Taken(own.clone()));
        assert!(remove(&program, &folders, false).is_err());
        assert!(own.exists());
    }

    /// The scripts an administrator would run, run as this user on a temporary folder.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_administrator_s_scripts_do_the_same() {
        let (_temp, program, mut folders) = set_up();
        // Made when it is not there, as on a new Mac.
        folders.own = folders.own.join("local/bin");
        let own = folders.own.join(NAME);
        run(&script(INSTALL, ""), &folders.own, &program).unwrap();
        assert_eq!(fs::read_link(&own).unwrap(), program);
        run(&script(INSTALL, ""), &folders.own, &program).unwrap();
        assert_eq!(find(&program, &folders), Link::Here);
        run(&script(REMOVE, ""), &folders.own, &program).unwrap();
        assert_eq!(find(&program, &folders), Link::Missing);

        fs::write(&own, "someone else's").unwrap();
        assert!(run(&script(INSTALL, ""), &folders.own, &program).is_err());
        assert!(run(&script(REMOVE, ""), &folders.own, &program).is_err());
        assert_eq!(fs::read_to_string(&own).unwrap(), "someone else's");
    }
}
