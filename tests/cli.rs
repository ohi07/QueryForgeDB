use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn session(dir: &Path, commands: &[u8]) -> Vec<u8> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_queryforgedb"))
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(commands).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    output.stdout
}

#[test]
fn reopen_relative_snapshot_in_new_process() {
    let dir = tempfile::tempdir().unwrap();
    let save = b"put name Ohi\nsave demo.qfdb\nquit\n";
    let load = b"get name\nload demo.qfdb\nget name\nquit\n";
    assert_eq!(session(dir.path(), save), b"OK\nOK\n");
    assert_eq!(session(dir.path(), load), b"(missing)\nOK\nOhi\n");
}

#[test]
fn parse_only_prints_syntax() {
    let dir = tempfile::tempdir().unwrap();
    let commands = b"put t keep\nparse DELETE FROM t;\nget t\nquit\n";
    let output = String::from_utf8(session(dir.path(), commands)).unwrap();
    assert!(output.contains("Delete {"));
    assert!(output.ends_with("keep\n"));
}
