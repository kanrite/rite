//! riteui must be a window program on Windows (ticket 429): built as a
//! console one, it opens a terminal that closes the board when it's closed.

#![cfg(windows)]

#[test]
fn riteui_is_a_window_program() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_riteui")).unwrap();
    // The PE header's offset is at 0x3c; its subsystem is 0x5c into it, 2
    // for a window program and 3 for a console one.
    let header = u32::from_le_bytes(program[0x3c..0x40].try_into().unwrap()) as usize;
    let subsystem = u16::from_le_bytes([program[header + 0x5c], program[header + 0x5d]]);
    assert_eq!(subsystem, 2);
}
