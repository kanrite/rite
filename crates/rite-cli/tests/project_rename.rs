//! `rite project rename` run from the folder that holds the project, as the
//! user guide says (ticket 428): on Windows that folder is the process's
//! own, which a test calling the library from elsewhere never sees.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Project {
    _tmp: tempfile::TempDir,
    root: PathBuf,
}

impl Project {
    /// `demo` cloned into `<root>/work/demo`, from bare local origins.
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(tmp.path()).unwrap();
        fs::write(
            root.join("gitconfig"),
            "[user]\n\tname = T\n\temail = t@example.com\n[commit]\n\tgpgsign = false\n",
        )
        .unwrap();
        fs::create_dir_all(root.join("work/demo")).unwrap();
        let project = Self { _tmp: tmp, root };
        for (name, file, text) in [
            ("demo-tickets", ".settings", "project = demo\n"),
            ("demo-documents", "README.md", "# demo\n"),
        ] {
            let seed = project.root.join("seed").join(name);
            fs::create_dir_all(&seed).unwrap();
            fs::write(seed.join(file), text).unwrap();
            // Only the tickets repository has a board.
            if name == "demo-tickets" {
                fs::create_dir_all(seed.join("tasks/backlog")).unwrap();
                fs::write(seed.join("tasks/backlog/.gitkeep"), "").unwrap();
            }
            let bare = project.root.join(format!("origins/{name}.git"));
            fs::create_dir_all(&bare).unwrap();
            project.git(&bare, &["init", "-q", "--bare", "-b", "main"]);
            project.git(&seed, &["init", "-q", "-b", "main"]);
            project.git(&seed, &["add", "-A"]);
            project.git(&seed, &["commit", "-q", "-m", "init"]);
            project.git(&seed, &["push", "-q", bare.to_str().unwrap(), "main"]);
            let clone = project.root.join("work/demo").join(name);
            project.git(
                &project.root,
                &[
                    "clone",
                    "-q",
                    bare.to_str().unwrap(),
                    clone.to_str().unwrap(),
                ],
            );
        }
        project
    }

    fn command(&self, program: &str, dir: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", self.root.join("gitconfig"))
            .env("XDG_CONFIG_HOME", self.root.join("config"))
            .env("XDG_STATE_HOME", self.root.join("state"))
            .env("XDG_DATA_HOME", self.root.join("data"));
        command
    }

    fn git(&self, dir: &Path, args: &[&str]) {
        let status = self.command("git", dir).args(args).status().unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn rename(&self, dir: &Path) -> (Output, String) {
        let out = self
            .command(env!("CARGO_BIN_EXE_rite"), dir)
            .args(["project", "rename", "demo", "acme"])
            .output()
            .unwrap();
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out, said)
    }
}

#[test]
fn renames_the_folder_it_is_run_from() {
    let project = Project::new();
    let (out, said) = project.rename(&project.root.join("work/demo"));
    assert!(out.status.success(), "{said}");
    assert!(
        project.root.join("work/acme/acme-tickets").is_dir(),
        "{said}"
    );
    assert!(!project.root.join("work/demo").exists(), "{said}");
}

/// Another program in the folder: Windows keeps its name, so the rest is
/// done and running again finishes once it's renamed by hand.
#[cfg(windows)]
#[test]
fn a_folder_held_open_keeps_its_name_and_the_rest_is_done() {
    let project = Project::new();
    let demo = project.root.join("work/demo");
    let mut holder = Command::new("cmd")
        .args(["/d", "/c", "pause"])
        .current_dir(&demo)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let (out, said) = project.rename(&demo);
    let _ = holder.kill();
    let _ = holder.wait();
    assert!(out.status.success(), "{said}");
    assert!(said.contains("keeps its name"), "{said}");
    assert!(demo.join("acme-tickets").is_dir(), "{said}");

    let acme = project.root.join("work/acme");
    fs::rename(&demo, &acme).unwrap();
    let (out, said) = project.rename(&acme);
    assert!(out.status.success(), "{said}");
    let registry =
        fs::read_to_string(project.root.join("config/kanrite/repos")).unwrap_or_default();
    assert!(!registry.contains("demo"), "{registry}");
}
