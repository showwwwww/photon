use std::process::Command;

use assert_cmd::prelude::*;
use predicates::str::contains;

use photon::domain::ParticleLedger;

#[test]
fn run_command_persists_a_particle_ledger() {
    let dir = tempfile::tempdir().unwrap();
    let ledger_path = dir.path().join("ledger.json");

    Command::cargo_bin("photon")
        .unwrap()
        .current_dir(dir.path())
        .args([
            "--ledger",
            ledger_path.to_str().unwrap(),
            "run",
            "example task",
        ])
        .assert()
        .success()
        .stdout(contains("Photon run completed"));

    let ledger = ParticleLedger::load_from_path(&ledger_path).unwrap();
    assert!(ledger.transitions.len() >= 6);
}
