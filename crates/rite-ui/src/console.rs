//! riteui's console on Windows (ticket 429).
//!
//! riteui is a window program, so Windows opens no terminal for it. But each
//! console program it starts (git, ssh, gh) would then open a window of its
//! own, so riteui attaches to an invisible console that they all inherit.
//! Nobody can type into that one, so a question git or ssh would ask there
//! is asked in a dialog instead.

use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

use windows_sys::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The variables [`hidden`] set, which a program that has a terminal of its
/// own must not take from riteui.
static SET_HERE: OnceLock<Vec<&str>> = OnceLock::new();

/// Writes to the terminal riteui was typed into, for `--help` and
/// `--version`. Output that already goes somewhere, a pipe or a file, is
/// left there: attaching would replace it. Does nothing with no terminal.
pub fn attach_parent() {
    // SAFETY: neither call touches memory of ours.
    unsafe {
        if GetStdHandle(STD_OUTPUT_HANDLE).is_null() {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

/// Gives riteui an invisible console and sends git's and ssh's questions to
/// a dialog. Call it first in `main`, while there is one thread.
pub fn hidden() {
    attach_hidden_console();
    ask_in_a_dialog();
}

/// A program started with `CREATE_NO_WINDOW` gets a console with no window.
/// Attaching to it keeps that console open after the program has gone. If
/// any step fails riteui still runs; windows may flash.
fn attach_hidden_console() {
    let Ok(mut holder) = Command::new("cmd")
        .args(["/d", "/c", "pause"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    else {
        return;
    };
    // The console takes a moment to appear.
    for _ in 0..400 {
        // SAFETY: takes a process id and touches no memory of ours.
        if unsafe { AttachConsole(holder.id()) } != 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let _ = holder.kill();
    let _ = holder.wait();
}

/// Sets what isn't set already: whatever the user chose stays.
fn ask_in_a_dialog() {
    let mut set = Vec::new();
    let mut default = |name: &'static str, value: &std::ffi::OsStr| {
        if std::env::var_os(name).is_none() {
            // SAFETY: `hidden` runs before riteui starts another thread.
            unsafe { std::env::set_var(name, value) };
            set.push(name);
        }
    };
    default("GIT_TERMINAL_PROMPT", "0".as_ref());
    default("SSH_ASKPASS_REQUIRE", "force".as_ref());
    if let Some(askpass) = git_askpass() {
        default("SSH_ASKPASS", askpass.as_os_str());
    }
    let _ = SET_HERE.set(set);
}

/// Git for Windows' password dialog.
fn git_askpass() -> Option<PathBuf> {
    let out = Command::new("git").arg("--exec-path").output().ok()?;
    let exec_path = String::from_utf8(out.stdout).ok()?;
    Some(askpass_beside(Path::new(exec_path.trim()))).filter(|path| path.is_file())
}

/// `<root>/bin/git-askpass.exe`, from git's `<root>/libexec/git-core`.
fn askpass_beside(exec_path: &Path) -> PathBuf {
    let root = exec_path.ancestors().nth(2).unwrap_or(exec_path);
    root.join("bin").join("git-askpass.exe")
}

/// Puts `env` back to asking in the terminal, for the terminal panel.
pub(crate) fn ask_in_the_terminal(env: &mut HashMap<String, String>) {
    for &name in SET_HERE.get().into_iter().flatten() {
        let value = match name {
            "GIT_TERMINAL_PROMPT" => "1",
            "SSH_ASKPASS_REQUIRE" => "never",
            // Empty is as good as unset to git.
            _ => "",
        };
        env.insert(name.to_string(), value.to_string());
    }
}

/// Keeps riteui's settings out of a program it opens for the user, such as
/// their editor, whose terminals ask for themselves.
pub(crate) fn leave_out_of(command: &mut Command) {
    for &name in SET_HERE.get().into_iter().flatten() {
        command.env_remove(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_dialog_is_found_from_gits_exec_path() {
        assert_eq!(
            askpass_beside(Path::new("C:/Git/ucrt64/libexec/git-core")),
            Path::new("C:/Git/ucrt64")
                .join("bin")
                .join("git-askpass.exe")
        );
    }
}
