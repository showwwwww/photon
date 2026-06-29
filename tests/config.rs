use std::fs;
use std::process::Command;

use assert_cmd::prelude::*;

use photon::config::{RuntimePolicyConfig, DEFAULT_CONFIG_PATH};
use photon::domain::{Operation, OperationStatus};
use photon::runtime::ParticleRuntime;

#[test]
fn missing_config_uses_safe_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join(DEFAULT_CONFIG_PATH);

    let config = RuntimePolicyConfig::load_or_default(&config_path).unwrap();
    assert!(config.dry_run);
    assert!(config.allowed_commands.is_empty());
    assert!(config.writable_paths.is_empty());
}

#[test]
fn config_init_writes_a_default_file() {
    let dir = tempfile::tempdir().unwrap();

    Command::cargo_bin("photon")
        .unwrap()
        .current_dir(dir.path())
        .args(["config", "init"])
        .assert()
        .success();

    let config_path = dir.path().join(DEFAULT_CONFIG_PATH);
    assert!(config_path.exists());

    let config = RuntimePolicyConfig::load_or_default(config_path).unwrap();
    assert_eq!(config, RuntimePolicyConfig::default());
}

#[test]
fn allowlisted_command_runs_only_when_dry_run_is_false_and_allowed() {
    let dir = tempfile::tempdir().unwrap();

    let dry_run_config = RuntimePolicyConfig {
        dry_run: true,
        allowed_commands: vec!["printf".to_owned()],
        writable_paths: Vec::new(),
    };
    let dry_run_runtime =
        ParticleRuntime::with_config(dry_run_config.to_runtime_config(dir.path()).unwrap());
    let dry_run_command = dry_run_runtime.execute_operation(Operation::RunCommand {
        program: "printf".to_owned(),
        args: vec!["hello".to_owned()],
    });
    assert_eq!(dry_run_command.status, OperationStatus::Simulated);

    let denied_config = RuntimePolicyConfig {
        dry_run: false,
        allowed_commands: Vec::new(),
        writable_paths: Vec::new(),
    };
    let denied_runtime =
        ParticleRuntime::with_config(denied_config.to_runtime_config(dir.path()).unwrap());
    let denied_command = denied_runtime.execute_operation(Operation::RunCommand {
        program: "printf".to_owned(),
        args: vec!["hello".to_owned()],
    });
    assert_eq!(denied_command.status, OperationStatus::Denied);

    let allowed_config = RuntimePolicyConfig {
        dry_run: false,
        allowed_commands: vec!["printf".to_owned()],
        writable_paths: Vec::new(),
    };
    let allowed_runtime =
        ParticleRuntime::with_config(allowed_config.to_runtime_config(dir.path()).unwrap());
    let allowed_command = allowed_runtime.execute_operation(Operation::RunCommand {
        program: "printf".to_owned(),
        args: vec!["hello".to_owned()],
    });
    assert_eq!(allowed_command.status, OperationStatus::Completed);
    assert_eq!(allowed_command.output.as_deref(), Some("hello"));
}

#[test]
fn write_paths_remain_constrained_to_runtime_root() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();

    let unsafe_config = RuntimePolicyConfig {
        dry_run: false,
        allowed_commands: Vec::new(),
        writable_paths: vec!["../outside".to_owned()],
    };
    assert!(unsafe_config.to_runtime_config(dir.path()).is_err());

    let config = RuntimePolicyConfig {
        dry_run: false,
        allowed_commands: Vec::new(),
        writable_paths: vec!["allowed".to_owned()],
    };
    let runtime = ParticleRuntime::with_config(config.to_runtime_config(dir.path()).unwrap());

    let allowed_write = runtime.execute_operation(Operation::WriteFile {
        path: "allowed/output.txt".to_owned(),
        contents: "inside".to_owned(),
    });
    assert_eq!(allowed_write.status, OperationStatus::Completed);
    assert_eq!(
        fs::read_to_string(dir.path().join("allowed/output.txt")).unwrap(),
        "inside"
    );

    let escaping_write = runtime.execute_operation(Operation::WriteFile {
        path: "../outside/output.txt".to_owned(),
        contents: "outside".to_owned(),
    });
    assert_eq!(escaping_write.status, OperationStatus::Denied);
    assert!(!outside.path().join("output.txt").exists());
}
