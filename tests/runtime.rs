use std::fs;

use photon::domain::{Operation, OperationStatus};
use photon::runtime::ParticleRuntime;

#[test]
fn runtime_executes_safe_read_and_evidence_operations() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("note.txt"), "hello photon").unwrap();
    let runtime = ParticleRuntime::new(dir.path());

    let read = runtime.execute_operation(Operation::ReadFile {
        path: "note.txt".to_owned(),
    });
    assert_eq!(read.status, OperationStatus::Completed);
    assert_eq!(read.output.as_deref(), Some("hello photon"));

    let evidence = runtime.execute_operation(Operation::RecordEvidence {
        label: "check".to_owned(),
        content: "runtime evidence".to_owned(),
    });
    assert_eq!(evidence.status, OperationStatus::Completed);
    assert_eq!(evidence.evidence.len(), 1);
}

#[test]
fn runtime_does_not_write_or_run_commands_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = ParticleRuntime::new(dir.path());

    let write = runtime.execute_operation(Operation::WriteFile {
        path: "created.txt".to_owned(),
        contents: "new content".to_owned(),
    });
    assert_eq!(write.status, OperationStatus::Simulated);
    assert!(!dir.path().join("created.txt").exists());

    let command = runtime.execute_operation(Operation::RunCommand {
        program: "cargo".to_owned(),
        args: vec!["test".to_owned()],
    });
    assert_eq!(command.status, OperationStatus::Denied);
}

#[test]
fn runtime_rejects_paths_that_escape_the_root() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = ParticleRuntime::new(dir.path());

    let read = runtime.execute_operation(Operation::ReadFile {
        path: "../outside.txt".to_owned(),
    });
    assert_eq!(read.status, OperationStatus::Denied);
}
