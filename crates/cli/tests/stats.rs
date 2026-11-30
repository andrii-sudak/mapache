//! `mapache-cli stats`: a file that doesn't read is a failure (exit code),
//! after the others are measured.

use std::process::Command;

#[test]
fn stats_fails_when_a_file_does_not_read() {
    let dir = std::env::temp_dir().join(format!("mapache-stats-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let good = dir.join("in.osm");
    std::fs::write(&good, "<?xml version='1.0' encoding='UTF-8'?>\n<osm version=\"0.6\"><node id=\"1\" version=\"1\" lat=\"0\" lon=\"0\"/></osm>\n").unwrap();
    let missing = dir.join("missing.osm");
    let run = |files: &[&std::path::Path]| Command::new(env!("CARGO_BIN_EXE_mapache-cli")).arg("stats").args(files).output().unwrap();

    let ok = run(&[&good]);
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    assert!(String::from_utf8_lossy(&ok.stdout).contains("1 nodes"));

    let bad = run(&[&missing, &good]);
    assert!(!bad.status.success());
    // The file that reads is still measured.
    assert!(String::from_utf8_lossy(&bad.stdout).contains("1 nodes"));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("1 of 2 files could not be read"));
    let _ = std::fs::remove_dir_all(&dir);
}
