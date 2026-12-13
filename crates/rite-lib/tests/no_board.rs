//! Telling "there is no board here" from a board that won't open, which
//! riteui's landing page treats differently (ticket 430). On its own, since
//! it changes the process's directory.

use std::fs;

use rite_lib::board::{Board, NoBoardHere};

#[test]
fn nothing_to_open_is_told_apart_from_a_failure() {
    let tmp = tempfile::tempdir().unwrap();
    std::env::set_current_dir(tmp.path()).unwrap();
    let Err(error) = Board::discover() else {
        panic!("an empty folder has no board");
    };
    assert!(error.is::<NoBoardHere>(), "{error}");

    // Two projects and no choice between them: that one has to be said.
    for name in ["a-tickets", "b-tickets"] {
        fs::create_dir_all(tmp.path().join(name).join("tasks/backlog")).unwrap();
        let status = std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(tmp.path().join(name))
            .status()
            .unwrap();
        assert!(status.success());
    }
    let Err(error) = Board::discover() else {
        panic!("two projects, neither chosen");
    };
    assert!(!error.is::<NoBoardHere>(), "{error}");
    // Out of the folder before it's removed, which Windows insists on.
    std::env::set_current_dir(std::env::temp_dir()).unwrap();
}
