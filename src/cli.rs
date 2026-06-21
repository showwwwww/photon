use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use clap::{Parser, Subcommand};
use uuid::Uuid;

use crate::domain::{
    Commitment, ExecutionResult, ExplorationContext, LedgerTransitionKind, ParticleLedger,
    ReopenReason, RuntimeConstraint, VerificationPolicy, VerificationStatus, WaveState,
};
use crate::lifecycle;
use crate::model::DeepSeekModelAdapter;
use crate::runtime::ParticleRuntime;

#[derive(Debug, Parser)]
#[command(name = "photon")]
#[command(about = "A dual-state coding-agent CLI: Wave exploration and Particle execution.")]
pub struct Cli {
    #[arg(
        long,
        global = true,
        default_value = ".photon/ledger.json",
        help = "Path to the Particle ledger JSON file"
    )]
    pub ledger: PathBuf,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    #[command(about = "Explore task possibilities in Wave State")]
    Wave {
        #[command(subcommand)]
        command: WaveCommands,
    },
    #[command(about = "Commit, execute, and verify Particle State transitions")]
    Particle {
        #[command(subcommand)]
        command: ParticleCommands,
    },
    #[command(about = "Inspect or export the Particle ledger")]
    Ledger {
        #[command(subcommand)]
        command: LedgerCommands,
    },
    #[command(about = "Run a minimal end-to-end Wave/Particle demo")]
    Run {
        #[arg(help = "Task description to expand and execute through the safe demo runtime")]
        task: String,
        #[arg(long, help = "Print the final summary as JSON")]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum WaveCommands {
    #[command(about = "Generate hypotheses and candidate plans for a task")]
    Expand {
        #[arg(help = "Task description to explore")]
        task: String,
        #[arg(long, help = "Write the Wave State JSON to this path")]
        output: Option<PathBuf>,
    },
    #[command(about = "Select a candidate plan and produce a commitment proposal")]
    Collapse {
        #[arg(help = "Candidate plan UUID; defaults to the first candidate")]
        candidate_id: Option<Uuid>,
        #[arg(
            long,
            help = "Read Wave State JSON from this path instead of the ledger"
        )]
        wave_file: Option<PathBuf>,
        #[arg(long, help = "Write the commitment proposal JSON to this path")]
        output: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub enum ParticleCommands {
    #[command(about = "Record a commitment in the Particle ledger")]
    Commit {
        #[arg(help = "Commitment proposal JSON path or committed UUID")]
        commitment_file_or_id: String,
    },
    #[command(about = "Execute a committed transition through the safe runtime")]
    Execute {
        #[arg(help = "Commitment UUID to execute")]
        commitment_id: Uuid,
    },
    #[command(about = "Verify a commitment's latest execution result")]
    Verify {
        #[arg(help = "Commitment UUID to verify")]
        commitment_id: Uuid,
    },
}

#[derive(Debug, Subcommand)]
pub enum LedgerCommands {
    #[command(about = "Show a concise ledger summary")]
    Show,
    #[command(about = "Print the full ledger JSON")]
    Export,
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    run_cli(cli)
}

pub fn run_cli(cli: Cli) -> Result<()> {
    match cli.command {
        Commands::Wave { command } => run_wave(command, &cli.ledger),
        Commands::Particle { command } => run_particle(command, &cli.ledger),
        Commands::Ledger { command } => run_ledger(command, &cli.ledger),
        Commands::Run { task, json } => run_demo(task, json, &cli.ledger),
    }
}

fn run_wave(command: WaveCommands, ledger_path: &Path) -> Result<()> {
    match command {
        WaveCommands::Expand { task, output } => {
            let explorer = DeepSeekModelAdapter::from_env();
            let context = ExplorationContext::new([format!(
                "CLI wave expand using {} adapter",
                if explorer.is_configured() {
                    "DeepSeek"
                } else {
                    "mock"
                }
            )]);
            let wave_state = lifecycle::expand(task, context, &explorer)?;

            let mut ledger = ParticleLedger::load_or_new(ledger_path)?;
            lifecycle::record_expansion(&wave_state, &mut ledger)?;
            ledger.save_to_path(ledger_path)?;

            if let Some(output) = output {
                write_json(&output, &wave_state)?;
                println!("wave state written to {}", output.display());
            } else {
                print_json(&wave_state)?;
            }
            Ok(())
        }
        WaveCommands::Collapse {
            candidate_id,
            wave_file,
            output,
        } => {
            let wave_state = match wave_file {
                Some(path) => read_json::<WaveState>(&path)?,
                None => {
                    let ledger = ParticleLedger::load_from_path(ledger_path)?;
                    latest_wave_state(&ledger)?
                }
            };
            let constraints = safe_constraints();
            let decision = lifecycle::collapse(&wave_state, &constraints, candidate_id)?;
            let commitment =
                lifecycle::commitment_from_decision(&wave_state, decision.clone(), constraints)?;

            let mut ledger = ParticleLedger::load_or_new(ledger_path)?;
            lifecycle::record_collapse(&decision, &mut ledger)?;
            ledger.save_to_path(ledger_path)?;

            if let Some(output) = output {
                write_json(&output, &commitment)?;
                println!("commitment proposal written to {}", output.display());
            } else {
                print_json(&commitment)?;
            }
            Ok(())
        }
    }
}

fn run_particle(command: ParticleCommands, ledger_path: &Path) -> Result<()> {
    match command {
        ParticleCommands::Commit {
            commitment_file_or_id,
        } => {
            let mut ledger = ParticleLedger::load_or_new(ledger_path)?;
            let commitment = load_commitment_reference(&commitment_file_or_id, &ledger)?;
            let transition = lifecycle::commit(&commitment, &mut ledger)?;
            ledger.save_to_path(ledger_path)?;
            println!(
                "committed {} as transition {}",
                commitment.id, transition.id
            );
            Ok(())
        }
        ParticleCommands::Execute { commitment_id } => {
            let mut ledger = ParticleLedger::load_from_path(ledger_path)?;
            let commitment = committed_from_ledger(&ledger, commitment_id)?;
            let runtime = ParticleRuntime::new(std::env::current_dir()?);
            let execution_result = lifecycle::execute(&commitment, &runtime);
            lifecycle::record_execution(&execution_result, &mut ledger)?;
            ledger.save_to_path(ledger_path)?;
            print_json(&execution_result)
        }
        ParticleCommands::Verify { commitment_id } => {
            let mut ledger = ParticleLedger::load_from_path(ledger_path)?;
            let execution_result = execution_from_ledger(&ledger, commitment_id)?;
            let verification = lifecycle::verify(&execution_result, &VerificationPolicy::default());
            lifecycle::record_verification(&verification, &mut ledger)?;

            if verification.status == VerificationStatus::Failed {
                if let Ok(prior_state) = latest_wave_state(&ledger) {
                    let reason = ReopenReason {
                        message: verification.message.clone(),
                        evidence: verification.evidence.clone(),
                    };
                    let reopened = lifecycle::reopen(reason.clone(), &prior_state);
                    lifecycle::record_reopen(&reopened, &reason, &mut ledger)?;
                }
            }

            ledger.save_to_path(ledger_path)?;
            print_json(&verification)
        }
    }
}

fn run_ledger(command: LedgerCommands, ledger_path: &Path) -> Result<()> {
    let ledger = ParticleLedger::load_from_path(ledger_path)?;
    match command {
        LedgerCommands::Show => {
            let summary = ledger.summarize_current_state();
            println!("ledger: {}", summary.ledger_id);
            println!("transitions: {}", summary.transition_count);
            println!("evidence: {}", summary.evidence_count);
            println!(
                "latest transition: {}",
                summary
                    .latest_transition
                    .map(|kind| format!("{:?}", kind))
                    .unwrap_or_else(|| "none".to_owned())
            );
            println!(
                "latest verification: {}",
                summary
                    .latest_verification_status
                    .map(|status| format!("{:?}", status))
                    .unwrap_or_else(|| "none".to_owned())
            );
            Ok(())
        }
        LedgerCommands::Export => print_json(&ledger),
    }
}

fn run_demo(task: String, json: bool, ledger_path: &Path) -> Result<()> {
    let explorer = DeepSeekModelAdapter::from_env();
    let context = ExplorationContext::new([format!(
        "End-to-end CLI demo using {} adapter",
        if explorer.is_configured() {
            "DeepSeek"
        } else {
            "mock"
        }
    )]);
    let mut ledger = ParticleLedger::load_or_new(ledger_path)?;

    let wave_state = lifecycle::expand(task, context, &explorer)?;
    lifecycle::record_expansion(&wave_state, &mut ledger)?;

    let constraints = safe_constraints();
    let decision = lifecycle::collapse(&wave_state, &constraints, None)?;
    lifecycle::record_collapse(&decision, &mut ledger)?;

    let commitment = lifecycle::commitment_from_decision(&wave_state, decision, constraints)?;
    lifecycle::commit(&commitment, &mut ledger)?;

    let runtime = ParticleRuntime::new(std::env::current_dir()?);
    let execution_result = lifecycle::execute(&commitment, &runtime);
    lifecycle::record_execution(&execution_result, &mut ledger)?;

    let verification = lifecycle::verify(&execution_result, &VerificationPolicy::default());
    lifecycle::record_verification(&verification, &mut ledger)?;

    if verification.status == VerificationStatus::Failed {
        let reason = ReopenReason {
            message: verification.message.clone(),
            evidence: verification.evidence.clone(),
        };
        let reopened = lifecycle::reopen(reason.clone(), &wave_state);
        lifecycle::record_reopen(&reopened, &reason, &mut ledger)?;
    }

    let final_summary = lifecycle::finalize(&ledger);
    lifecycle::record_finalize(&final_summary, &mut ledger)?;
    ledger.save_to_path(ledger_path)?;

    if json {
        print_json(&final_summary)?;
    } else {
        println!("Photon run completed");
        println!("commitment: {}", commitment.id);
        println!("verification: {:?}", verification.status);
        println!("ledger: {}", ledger_path.display());
        println!("message: {}", final_summary.message);
    }
    Ok(())
}

fn safe_constraints() -> Vec<RuntimeConstraint> {
    vec![
        RuntimeConstraint::ReadOnlyByDefault,
        RuntimeConstraint::DryRun,
        RuntimeConstraint::RequireVerification,
    ]
}

fn latest_wave_state(ledger: &ParticleLedger) -> Result<WaveState> {
    ledger
        .transitions
        .iter()
        .rev()
        .filter(|transition| transition.kind == LedgerTransitionKind::Expanded)
        .filter_map(|transition| transition.payload.clone())
        .find_map(|payload| serde_json::from_value::<WaveState>(payload).ok())
        .ok_or_else(|| anyhow!("no Wave State found in ledger; run `photon wave expand` first"))
}

fn load_commitment_reference(reference: &str, ledger: &ParticleLedger) -> Result<Commitment> {
    let path = Path::new(reference);
    if path.exists() {
        return read_json(path);
    }

    let id = Uuid::parse_str(reference).with_context(|| {
        format!("commitment reference is neither a file nor a UUID: {reference}")
    })?;
    committed_from_ledger(ledger, id)
}

fn committed_from_ledger(ledger: &ParticleLedger, commitment_id: Uuid) -> Result<Commitment> {
    ledger
        .transitions
        .iter()
        .rev()
        .filter(|transition| {
            transition.kind == LedgerTransitionKind::Committed
                && transition.commitment_id == Some(commitment_id)
        })
        .filter_map(|transition| transition.payload.clone())
        .find_map(|payload| serde_json::from_value::<Commitment>(payload).ok())
        .ok_or_else(|| anyhow!("committed transition not found: {commitment_id}"))
}

fn execution_from_ledger(ledger: &ParticleLedger, commitment_id: Uuid) -> Result<ExecutionResult> {
    ledger
        .transitions
        .iter()
        .rev()
        .filter(|transition| {
            transition.kind == LedgerTransitionKind::Executed
                && transition.commitment_id == Some(commitment_id)
        })
        .filter_map(|transition| transition.payload.clone())
        .find_map(|payload| serde_json::from_value::<ExecutionResult>(payload).ok())
        .ok_or_else(|| anyhow!("execution result not found: {commitment_id}"))
}

fn read_json<T: serde::de::DeserializeOwned>(path: impl AsRef<Path>) -> Result<T> {
    let path = path.as_ref();
    let input = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&input).with_context(|| format!("parse JSON {}", path.display()))
}

fn write_json<T: serde::Serialize>(path: impl AsRef<Path>, value: &T) -> Result<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .with_context(|| format!("create output directory {}", parent.display()))?;
        }
    }
    fs::write(path, serde_json::to_string_pretty(value)?)
        .with_context(|| format!("write {}", path.display()))
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}
