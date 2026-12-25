//! Small things that the app asks of the computer.

use chrono::Timelike;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// Names a folder where the tests keep what would touch your computer: the Trash, the passwords, and a list with what
/// the app wanted to open.
pub const REHEARSAL: &str = "OFFSTREAM_REHEARSAL";

/// The folder of the test in progress. The app that you install never has one.
pub(crate) fn rehearsal() -> Option<PathBuf> {
    cfg!(debug_assertions).then(|| std::env::var_os(REHEARSAL)).flatten().map(PathBuf::from)
}

/// In a test, writes down what the app wanted to do and says that it is done.
fn pretend(what: &str) -> bool {
    let Some(folder) = rehearsal() else { return false };
    let list = std::fs::create_dir_all(&folder).and_then(|()| std::fs::File::options().create(true).append(true).open(folder.join("asked")));
    list.and_then(|mut list| writeln!(list, "{what}")).expect("a test can write in its folder");
    true
}

/// The hour of the clock on the wall, from 0 to 23.
pub fn hour() -> u8 {
    chrono::Local::now().hour() as u8
}

/// Whether an hour is inside "from 23 to 7". The same hour twice means the whole day.
pub fn is_open(hours: Option<(u8, u8)>, hour: u8) -> bool {
    match hours {
        Some((from, to)) if from < to => (from..to).contains(&hour),
        Some((from, to)) if from > to => hour >= from || hour < to,
        _ => true,
    }
}

/// Keeps the computer awake while it lives.
pub struct Awake(Option<Child>);

impl Awake {
    pub fn start() -> Self {
        let program = if pretend("stay awake") {
            None
        } else if cfg!(target_os = "macos") {
            // It also ends by itself if the app dies.
            Command::new("/usr/bin/caffeinate").args(["-i", "-w", &std::process::id().to_string()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()
        } else {
            None
        };
        Self(program)
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        pretend("rest again");
        if let Some(child) = &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub fn sleep() {
    if pretend("sleep") {
        return;
    }
    if cfg!(target_os = "macos") {
        let _ = Command::new("/usr/bin/pmset").arg("sleepnow").status();
    } else if cfg!(target_os = "linux") {
        let _ = Command::new("systemctl").arg("suspend").status();
    }
}

/// Opens a file, or shows it in its folder.
pub fn show(file: &str, in_folder: bool) {
    if pretend(&format!("{} {file}", if in_folder { "show" } else { "open" })) {
        return;
    }
    let path = Path::new(file);
    let folder = path.parent().unwrap_or(path);
    let mut command = if cfg!(target_os = "macos") {
        let mut open = Command::new("/usr/bin/open");
        if in_folder {
            open.arg("-R");
        }
        open.arg(path);
        open
    } else {
        let mut open = Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" });
        open.arg(if in_folder { folder } else { path });
        open
    };
    let _ = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Runs your program with the files of a download. It goes without a shell, so a name can't become a command.
pub fn run_script(script: &str, files: &[String], url: &str) -> Result<(), String> {
    let status = Command::new(Path::new(script)).args(files).env("DOWNLOAD_URL", url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{script} ended with {status}")),
        Err(error) => Err(format!("{script}: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_can_cross_midnight() {
        let night = Some((23, 7));
        assert_eq!([22, 23, 0, 6, 7].map(|hour| is_open(night, hour)), [false, true, true, true, false]);
        assert!(is_open(Some((1, 7)), 1) && !is_open(Some((1, 7)), 7) && is_open(None, 12) && is_open(Some((5, 5)), 12));
    }
}
