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
        .stdout(contains("stage: Expand"))
        .stdout(contains("stage: Collapse"))
        .stdout(contains("stage: Commit"))
        .stdout(contains("stage: Execute"))
        .stdout(contains("stage: Verify"))
        .stdout(contains("stage: Finalize"))
        .stdout(contains("Photon run completed"));

    let ledger = ParticleLedger::load_from_path(&ledger_path).unwrap();
    assert!(ledger.transitions.len() >= 6);
}

#[test]
fn wave_inspect_displays_candidate_plan_details() {
    let dir = tempfile::tempdir().unwrap();

    Command::cargo_bin("photon")
        .unwrap()
        .current_dir(dir.path())
        .args(["wave", "expand", "inspectable task"])
        .assert()
        .success()
        .stdout(contains("Wave State:"))
        .stdout(contains("candidate plans:"))
        .stdout(contains("operations:"))
        .stdout(contains("expected evidence:"))
        .stdout(contains("risks:"));

    Command::cargo_bin("photon")
        .unwrap()
        .current_dir(dir.path())
        .args(["wave", "inspect"])
        .assert()
        .success()
        .stdout(contains("Wave State:"))
        .stdout(contains("candidate plans:"))
        .stdout(contains("RecordEvidence"));
}

#[test]
fn wave_collapse_uses_latest_wave_state_and_prints_commitment() {
    let dir = tempfile::tempdir().unwrap();

    Command::cargo_bin("photon")
        .unwrap()
        .current_dir(dir.path())
        .args(["wave", "expand", "collapse from latest"])
        .assert()
        .success();

    Command::cargo_bin("photon")
        .unwrap()
        .current_dir(dir.path())
        .args(["wave", "collapse"])
        .assert()
        .success()
        .stdout(contains("Commitment Proposal:"))
        .stdout(contains("candidate:"))
        .stdout(contains("operations:"))
        .stdout(contains("expected evidence:"));
}

#[test]
fn ledger_human_views_show_verbose_details_and_transitions() {
    let dir = tempfile::tempdir().unwrap();

    Command::cargo_bin("photon")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "ledger output task"])
        .assert()
        .success();

    Command::cargo_bin("photon")
        .unwrap()
        .current_dir(dir.path())
        .args(["ledger", "show", "--verbose"])
        .assert()
        .success()
        .stdout(contains("ledger:"))
        .stdout(contains("recent transitions:"))
        .stdout(contains("evidence:"));

    Command::cargo_bin("photon")
        .unwrap()
        .current_dir(dir.path())
        .args(["ledger", "transitions"])
        .assert()
        .success()
        .stdout(contains("Expanded"))
        .stdout(contains("Finalized"));
}
