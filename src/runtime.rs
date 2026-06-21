use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use chrono::Utc;
use thiserror::Error;
use uuid::Uuid;

use crate::domain::{
    Commitment, Evidence, EvidenceSource, ExecutionResult, Operation, OperationOutcome,
    OperationStatus, VerificationStatus,
};

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("path escapes runtime root: {0}")]
    PathEscapesRoot(String),
    #[error("unsafe path component in {0}")]
    UnsafePath(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub root: PathBuf,
    pub dry_run: bool,
    pub command_allowlist: BTreeSet<String>,
    pub writable_paths: Vec<PathBuf>,
}

impl RuntimeConfig {
    pub fn safe(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            dry_run: true,
            command_allowlist: BTreeSet::new(),
            writable_paths: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParticleRuntime {
    config: RuntimeConfig,
}

impl ParticleRuntime {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            config: RuntimeConfig::safe(root),
        }
    }

    pub fn with_config(config: RuntimeConfig) -> Self {
        Self { config }
    }

    pub fn root(&self) -> &Path {
        &self.config.root
    }

    pub fn execute_commitment(&self, commitment: &Commitment) -> ExecutionResult {
        let outcomes = commitment
            .candidate_plan
            .operations
            .iter()
            .cloned()
            .map(|operation| self.execute_operation(operation))
            .collect();

        ExecutionResult {
            commitment_id: commitment.id,
            outcomes,
            completed_at: Utc::now(),
        }
    }

    pub fn execute_operation(&self, operation: Operation) -> OperationOutcome {
        match operation.clone() {
            Operation::ReadFile { path } => self.read_file(operation, &path),
            Operation::WriteFile { path, contents } => self.write_file(operation, &path, &contents),
            Operation::ApplyPatch { patch } => self.apply_patch(operation, &patch),
            Operation::RunCommand { program, args } => self.run_command(operation, &program, &args),
            Operation::GitDiff => self.git_diff(operation),
            Operation::RecordEvidence { label, content } => {
                self.record_evidence(operation, &label, &content)
            }
        }
    }

    fn read_file(&self, operation: Operation, path: &str) -> OperationOutcome {
        match self.resolve_path(path) {
            Ok(resolved) => match fs::read_to_string(&resolved) {
                Ok(contents) => {
                    let evidence = Evidence::new(
                        EvidenceSource::FileSnapshot,
                        format!("Read {}", path),
                        format!("{} bytes", contents.len()),
                    );
                    outcome(
                        operation,
                        OperationStatus::Completed,
                        OutcomeData {
                            output: Some(contents),
                            before: Some(format!("path: {}", resolved.display())),
                            evidence: vec![evidence],
                            verification_status: Some(VerificationStatus::Passed),
                            ..OutcomeData::default()
                        },
                    )
                }
                Err(error) => failed_outcome(operation, format!("read {}: {}", path, error)),
            },
            Err(error) => denied_outcome(operation, error.to_string()),
        }
    }

    fn write_file(&self, operation: Operation, path: &str, contents: &str) -> OperationOutcome {
        match self.resolve_path(path) {
            Ok(resolved) => {
                let before = fs::read_to_string(&resolved).ok();
                let evidence = Evidence::new(
                    EvidenceSource::RuntimeOutput,
                    format!("Prepared write {}", path),
                    format!("{} bytes", contents.len()),
                );

                if self.config.dry_run {
                    return outcome(
                        operation,
                        OperationStatus::Simulated,
                        OutcomeData {
                            output: Some(format!("dry-run write to {}", path)),
                            before,
                            after: Some(contents.to_owned()),
                            evidence: vec![evidence],
                            verification_status: Some(VerificationStatus::Pending),
                            ..OutcomeData::default()
                        },
                    );
                }

                if !self.is_writable(&resolved) {
                    return denied_outcome(
                        operation,
                        format!("write path is not allowlisted: {}", path),
                    );
                }

                if let Some(parent) = resolved.parent() {
                    if let Err(error) = fs::create_dir_all(parent) {
                        return failed_outcome(operation, error.to_string());
                    }
                }

                match fs::write(&resolved, contents) {
                    Ok(()) => outcome(
                        operation,
                        OperationStatus::Completed,
                        OutcomeData {
                            output: Some(format!("wrote {}", path)),
                            before,
                            after: Some(contents.to_owned()),
                            evidence: vec![evidence],
                            verification_status: Some(VerificationStatus::Passed),
                            ..OutcomeData::default()
                        },
                    ),
                    Err(error) => failed_outcome(operation, error.to_string()),
                }
            }
            Err(error) => denied_outcome(operation, error.to_string()),
        }
    }

    fn apply_patch(&self, operation: Operation, patch: &str) -> OperationOutcome {
        let evidence = Evidence::new(
            EvidenceSource::RuntimeOutput,
            "Patch captured",
            format!("{} bytes of patch text", patch.len()),
        );
        outcome(
            operation,
            OperationStatus::Simulated,
            OutcomeData {
                output: Some(
                    "patch application is simulated in the first runtime skeleton".to_owned(),
                ),
                after: Some(patch.to_owned()),
                evidence: vec![evidence],
                verification_status: Some(VerificationStatus::Pending),
                ..OutcomeData::default()
            },
        )
    }

    fn run_command(
        &self,
        operation: Operation,
        program: &str,
        args: &[String],
    ) -> OperationOutcome {
        if !self.config.command_allowlist.contains(program) {
            return denied_outcome(
                operation,
                format!("command is not allowlisted by the runtime: {}", program),
            );
        }

        if self.config.dry_run {
            let evidence = Evidence::new(
                EvidenceSource::RuntimeOutput,
                format!("Prepared command {}", program),
                format!("args: {:?}", args),
            );
            return outcome(
                operation,
                OperationStatus::Simulated,
                OutcomeData {
                    output: Some(format!("dry-run command: {} {}", program, args.join(" "))),
                    evidence: vec![evidence],
                    verification_status: Some(VerificationStatus::Pending),
                    ..OutcomeData::default()
                },
            );
        }

        match Command::new(program)
            .args(args)
            .current_dir(&self.config.root)
            .output()
        {
            Ok(output) => {
                let mut details = String::new();
                details.push_str(&String::from_utf8_lossy(&output.stdout));
                details.push_str(&String::from_utf8_lossy(&output.stderr));
                let status = if output.status.success() {
                    OperationStatus::Completed
                } else {
                    OperationStatus::Failed
                };
                let verification_status = if output.status.success() {
                    VerificationStatus::Passed
                } else {
                    VerificationStatus::Failed
                };
                let evidence = Evidence::new(
                    EvidenceSource::RuntimeOutput,
                    format!("Ran command {}", program),
                    format!("exit: {:?}\n{}", output.status.code(), details),
                );
                outcome(
                    operation,
                    status,
                    OutcomeData {
                        output: Some(details),
                        evidence: vec![evidence],
                        verification_status: Some(verification_status),
                        ..OutcomeData::default()
                    },
                )
            }
            Err(error) => failed_outcome(operation, error.to_string()),
        }
    }

    fn git_diff(&self, operation: Operation) -> OperationOutcome {
        match Command::new("git")
            .args(["diff", "--"])
            .current_dir(&self.config.root)
            .output()
        {
            Ok(output) => {
                let diff = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let success = output.status.success();
                let evidence = Evidence::new(
                    EvidenceSource::GitDiff,
                    "Captured git diff",
                    if success {
                        format!("{} bytes", diff.len())
                    } else {
                        stderr.clone()
                    },
                );
                outcome(
                    operation,
                    if success {
                        OperationStatus::Completed
                    } else {
                        OperationStatus::Failed
                    },
                    OutcomeData {
                        output: Some(diff),
                        error: (!success).then_some(stderr),
                        evidence: vec![evidence],
                        verification_status: Some(if success {
                            VerificationStatus::Passed
                        } else {
                            VerificationStatus::Failed
                        }),
                        ..OutcomeData::default()
                    },
                )
            }
            Err(error) => failed_outcome(operation, error.to_string()),
        }
    }

    fn record_evidence(
        &self,
        operation: Operation,
        label: &str,
        content: &str,
    ) -> OperationOutcome {
        let evidence = Evidence::new(EvidenceSource::Manual, label, content);
        outcome(
            operation,
            OperationStatus::Completed,
            OutcomeData {
                output: Some(format!("recorded evidence: {}", label)),
                evidence: vec![evidence],
                verification_status: Some(VerificationStatus::Passed),
                ..OutcomeData::default()
            },
        )
    }

    fn resolve_path(&self, path: &str) -> Result<PathBuf, RuntimeError> {
        let requested = Path::new(path);
        if path_has_unsafe_components(requested) {
            return Err(RuntimeError::UnsafePath(path.to_owned()));
        }

        let root = self
            .config
            .root
            .canonicalize()
            .unwrap_or_else(|_| self.config.root.clone());
        let resolved = if requested.is_absolute() {
            requested.to_path_buf()
        } else {
            root.join(requested)
        };

        let comparable = resolved.canonicalize().unwrap_or_else(|_| resolved.clone());
        if comparable.starts_with(&root) {
            Ok(resolved)
        } else {
            Err(RuntimeError::PathEscapesRoot(path.to_owned()))
        }
    }

    fn is_writable(&self, path: &Path) -> bool {
        self.config
            .writable_paths
            .iter()
            .any(|allowed| path.starts_with(self.config.root.join(allowed)))
    }
}

fn path_has_unsafe_components(path: &Path) -> bool {
    path.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::Prefix(_) | Component::RootDir
        )
    })
}

#[derive(Debug, Default)]
struct OutcomeData {
    output: Option<String>,
    error: Option<String>,
    before: Option<String>,
    after: Option<String>,
    evidence: Vec<Evidence>,
    verification_status: Option<VerificationStatus>,
}

fn outcome(operation: Operation, status: OperationStatus, data: OutcomeData) -> OperationOutcome {
    OperationOutcome {
        id: Uuid::new_v4(),
        operation,
        status,
        output: data.output,
        error: data.error,
        evidence: data.evidence,
        before: data.before,
        after: data.after,
        timestamp: Utc::now(),
        verification_status: data.verification_status,
    }
}

fn denied_outcome(operation: Operation, message: String) -> OperationOutcome {
    let evidence = Evidence::new(EvidenceSource::RuntimeOutput, "Operation denied", &message);
    outcome(
        operation,
        OperationStatus::Denied,
        OutcomeData {
            error: Some(message),
            evidence: vec![evidence],
            verification_status: Some(VerificationStatus::Failed),
            ..OutcomeData::default()
        },
    )
}

fn failed_outcome(operation: Operation, message: String) -> OperationOutcome {
    let evidence = Evidence::new(EvidenceSource::RuntimeOutput, "Operation failed", &message);
    outcome(
        operation,
        OperationStatus::Failed,
        OutcomeData {
            error: Some(message),
            evidence: vec![evidence],
            verification_status: Some(VerificationStatus::Failed),
            ..OutcomeData::default()
        },
    )
}
