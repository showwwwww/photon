use std::fs;
use std::process::Command;

use assert_cmd::prelude::*;

use photon::config::RuntimePolicyConfig;
use photon::domain::{ExecutionResult, Operation, OperationStatus, ParticleLedger};
use photon::lifecycle;
use photon::runtime::ParticleRuntime;

#[test]
fn dry_run_patch_validates_without_mutating_files() {
    let dir = git_repo_with_note("hello\n");
    let runtime = ParticleRuntime::new(dir.path());

    let outcome = runtime.execute_operation(Operation::ApplyPatch {
        patch: note_patch("hello", "hello photon"),
    });

    assert_eq!(outcome.status, OperationStatus::Simulated);
    assert_eq!(
        fs::read_to_string(dir.path().join("note.txt")).unwrap(),
        "hello\n"
    );
    assert!(outcome
        .evidence
        .iter()
        .any(|evidence| evidence.summary == "Patch validation"));
}

#[test]
fn invalid_patch_fails_verification() {
    let dir = git_repo_with_note("hello\n");
    let runtime = ParticleRuntime::new(dir.path());

    let outcome = runtime.execute_operation(Operation::ApplyPatch {
        patch: note_patch("missing", "hello photon"),
    });
    assert_eq!(outcome.status, OperationStatus::Failed);

    let execution = ExecutionResult {
        commitment_id: uuid::Uuid::new_v4(),
        outcomes: vec![outcome],
        completed_at: chrono::Utc::now(),
    };
    let verification = lifecycle::verify(&execution, &Default::default());
    assert_eq!(
        verification.status,
        photon::domain::VerificationStatus::Failed
    );
}

#[test]
fn valid_patch_applies_only_with_explicit_non_dry_run_policy() {
    let dry_run_dir = git_repo_with_note("hello\n");
    let dry_run_runtime = ParticleRuntime::new(dry_run_dir.path());
    let dry_run = dry_run_runtime.execute_operation(Operation::ApplyPatch {
        patch: note_patch("hello", "hello photon"),
    });
    assert_eq!(dry_run.status, OperationStatus::Simulated);
    assert_eq!(
        fs::read_to_string(dry_run_dir.path().join("note.txt")).unwrap(),
        "hello\n"
    );

    let denied_dir = git_repo_with_note("hello\n");
    let denied_config = RuntimePolicyConfig {
        dry_run: false,
        allowed_commands: Vec::new(),
        writable_paths: Vec::new(),
    };
    let denied_runtime =
        ParticleRuntime::with_config(denied_config.to_runtime_config(denied_dir.path()).unwrap());
    let denied = denied_runtime.execute_operation(Operation::ApplyPatch {
        patch: note_patch("hello", "hello photon"),
    });
    assert_eq!(denied.status, OperationStatus::Denied);

    let allowed_dir = git_repo_with_note("hello\n");
    let allowed_config = RuntimePolicyConfig {
        dry_run: false,
        allowed_commands: Vec::new(),
        writable_paths: vec!["note.txt".to_owned()],
    };
    let allowed_runtime = ParticleRuntime::with_config(
        allowed_config
            .to_runtime_config(allowed_dir.path())
            .unwrap(),
    );
    let applied = allowed_runtime.execute_operation(Operation::ApplyPatch {
        patch: note_patch("hello", "hello photon"),
    });
    assert_eq!(applied.status, OperationStatus::Completed);
    assert_eq!(
        fs::read_to_string(allowed_dir.path().join("note.txt")).unwrap(),
        "hello photon\n"
    );
    assert!(applied
        .evidence
        .iter()
        .any(|evidence| evidence.summary == "Git diff after patch application"));
}

#[test]
fn cli_apply_patch_records_ledger_evidence() {
    let dir = git_repo_with_note("hello\n");
    let patch_path = dir.path().join("change.patch");
    fs::write(&patch_path, note_patch("hello", "hello photon")).unwrap();

    Command::cargo_bin("photon")
        .unwrap()
        .current_dir(dir.path())
        .args(["particle", "apply-patch", patch_path.to_str().unwrap()])
        .assert()
        .success();

    assert_eq!(
        fs::read_to_string(dir.path().join("note.txt")).unwrap(),
        "hello\n"
    );

    let ledger = ParticleLedger::load_from_path(dir.path().join(".photon/ledger.json")).unwrap();
    assert!(ledger
        .transitions
        .iter()
        .flat_map(|transition| transition.evidence.iter())
        .any(|evidence| evidence.summary == "Patch validation"));
}

fn git_repo_with_note(contents: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    run_git(dir.path(), &["init"]);
    fs::write(dir.path().join("note.txt"), contents).unwrap();
    run_git(dir.path(), &["add", "note.txt"]);
    dir
}

fn run_git(dir: &std::path::Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
}

fn note_patch(before: &str, after: &str) -> String {
    format!(
        "\
diff --git a/note.txt b/note.txt
--- a/note.txt
+++ b/note.txt
@@ -1 +1 @@
-{}
+{}
",
        before, after
    )
}
