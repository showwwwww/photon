# Photon

**A dual-state agent-runtime experiment for exploratory reasoning and verifiable execution.**

Photon is an open-source CLI/runtime architecture built around a simple premise: the LLM should not be the operating system. It should be the exploration engine.

Most coding agents center the product around a single model loop: think, call a tool, observe, continue. Photon explores a different center of gravity. It treats intelligence as two complementary states:

- **Wave State**: probabilistic reasoning, exploration, synthesis, ambiguity, and hypothesis generation.
- **Particle State**: typed commitments, executable plans, state transitions, evidence, permissions, rollback, and verification.

The goal is not to hide software engineering behind a chat box. The goal is to build an agent runtime where neural reasoning and structured execution cooperate without pretending to be the same thing.

> Project status: Photon is an MVP release candidate. The implementation is intentionally small: typed Wave/Particle state, a Particle ledger, local runtime policy, safe patch handling, human-readable lifecycle inspection, a deterministic mock Wave adapter, and optional typed DeepSeek expansion behind a feature-gated live HTTP path. The broader product direction below remains a roadmap, not a claim of full autonomous coding-agent capability.

## Why Another Coding Agent?

Claude Code, Codex, Aider, OpenCode, and related projects have made agentic coding feel real. They are powerful tools, and Photon is not trying to dismiss them.

Photon asks a narrower systems question:

**What if the model is not the loop?**

LLMs are excellent at expanding a possibility space. They can read messy context, infer intent, propose designs, and generate plausible changes. But software delivery also depends on things that should not be probabilistic:

- Which files changed?
- What permissions were granted?
- Which plan was accepted?
- Which command actually ran?
- Which tests, typechecks, and linters passed?
- Which evidence supports the final answer?
- How can a failed action be rolled back or reopened?

Photon treats those questions as runtime responsibilities, not model habits.

## The Core Idea

Photon replaces the usual agent loop:

```text
Thought -> Action -> Observation
```

with a dual-state lifecycle:

```text
Expand -> Collapse -> Commit -> Execute -> Verify -> Reopen / Finalize
```

The LLM expands the field of possible solutions. The runtime collapses that field into structured commitments. Execution happens against a ledgered state machine, with verification and evidence as first-class outputs.

## Wave State And Particle State

| Dimension | Wave State | Particle State |
| --- | --- | --- |
| Primary role | Explore possibilities | Commit to executable reality |
| Nature | Probabilistic, generative, ambiguous | Structured, constrained, auditable |
| Typical engine | LLM reasoning | Runtime, planners, state machines, tools |
| Output | Hypotheses, options, sketches, explanations | Typed plans, patches, commands, tests, evidence |
| Failure mode | Plausible but ungrounded | Rigid but verifiable |
| Engineering anchor | "What could be true?" | "What changed, and how do we know?" |

Wave State is where the agent can be creative. Particle State is where the system must be accountable.

## Architecture Overview

```mermaid
flowchart LR
    U["Developer intent"] --> W["Wave State<br/>LLM exploration"]
    W --> C["Collapse<br/>select and type a plan"]
    C --> P["Particle State<br/>runtime state machine"]
    P --> E["Execute<br/>git, shell, LSP, tests, tools"]
    E --> V["Verify<br/>checks, evidence, constraints"]
    V -->|passes| F["Finalize<br/>answer with ledgered evidence"]
    V -->|fails or incomplete| R["Reopen<br/>return structured feedback"]
    R --> W

    P --> L["State transition ledger"]
    E --> L
    V --> L
```

In this model, the runtime is not a passive tool layer. It is the reality layer. The model may propose, explain, and revise, but the runtime owns facts about files, commands, permissions, diffs, tests, and state transitions.

## Lifecycle

### 1. Expand

The agent enters Wave State. It reads context, searches the codebase, forms hypotheses, compares possible approaches, and identifies uncertainty.

Expansion is intentionally broad, but it should produce inspectable candidates rather than private mysticism.

### 2. Collapse

The system narrows the possibility space into a structured plan. A collapsed plan should be typed enough for the runtime to reason about:

- target files
- intended edits
- required tools
- permissions
- expected verification steps
- rollback strategy when applicable

Collapse is the boundary where "the model thinks this might work" becomes "the system is prepared to try this."

### 3. Commit

The agent commits to a specific state transition before execution. This does not necessarily mean a Git commit. It means the runtime records intent:

- what action is about to happen
- why it is authorized
- what preconditions exist
- what outcome will count as success

### 4. Execute

Execution belongs to the Particle layer. In the MVP, the runtime handles safe file reads, dry-run writes, allowlisted shell commands, git diff capture, and unified diff patch validation/application under policy. Language-server, workflow-engine, and richer tool integrations are planned.

The model can guide execution, but execution should not be an unstructured continuation of prose.

### 5. Verify

Verification is not decorative. Every meaningful transition should produce evidence:

- tests
- typechecks
- lint results
- generated diffs
- file hashes
- command outputs
- policy checks
- reviewer-readable summaries

When verification fails, the system should be able to reopen the problem with specific evidence rather than vague regret.

### 6. Reopen Or Finalize

If the evidence contradicts the plan, Photon reopens the Wave State with structured feedback from reality. If the evidence supports the plan, Photon finalizes with a concise account of what changed and how it was verified.

## Runtime Principles

- **The LLM explores.** It expands context, drafts hypotheses, explains tradeoffs, and proposes candidate paths.
- **The runtime owns reality.** Files, commands, permissions, diffs, tests, and external effects belong to deterministic systems wherever possible.
- **Every action becomes a state transition.** The agent should be able to explain not just what it did, but which state changed and why.
- **Verification is part of the design.** A change without evidence remains provisional.
- **Plans collapse into typed commitments.** The system should move from free-form reasoning into structured intent before it mutates the world.
- **Evidence is recorded.** The final answer should be backed by a ledger of actions and checks, not just confidence.
- **Rollback is a runtime concern.** Reversibility should be designed into risky transitions instead of improvised after failure.

## CLI Interaction Model

Photon's CLI should make the dual-state lifecycle visible without making the developer babysit the agent.

The first implementation exposes the lifecycle directly:

```text
photon wave expand <task>
photon wave inspect
photon wave collapse [candidate-id] [--wave-file wave.json]
photon particle commit <commitment-file-or-id>
photon particle execute <commitment-id>
photon particle verify <commitment-id>
photon particle apply-patch <patch-file>
photon ledger show
photon ledger show --verbose
photon ledger transitions
photon ledger export
photon config init
photon config show
photon run <task>
```

The intended feeling is closer to operating a careful engineering instrument than chatting with a code generator:

```text
photon run "record a first auditable task"
photon ledger show
```

The default ledger path is `.photon/ledger.json`. Use `--ledger <path>` to point commands at another ledger. The runtime is conservative by default: writes are dry-run simulated, shell commands are denied unless allowlisted in `.photon/config.json`, patch application validates first, and tests/command output/file snapshots are treated as evidence rather than model memory.

## DeepSeek Strategy

DeepSeek-style reasoner and coder models are especially interesting for Photon's Wave layer because the architecture benefits from models that can sustain long technical exploration, compare implementation strategies, and generate high-quality code candidates.

Photon's design direction is to pair those model strengths with deterministic Particle-layer systems:

- **DeepSeek Reasoner / coder-style models** for exploration, decomposition, candidate patches, and repair hypotheses.
- **Git** for diff boundaries, branch state, rollback, and review artifacts.
- **Tree-sitter** for syntax-aware code structure and scoped edits.
- **LSP servers** for symbols, diagnostics, references, and language-native feedback.
- **Test runners and typecheckers** for executable evidence.
- **Constraint engines and workflow runners** for policy, permissions, and repeatable transitions.
- **State ledgers** for auditable history across plan, execution, and verification.

The model supplies imagination and synthesis. The runtime supplies accountability.

## Comparison With Existing Agents

Photon is not a claim that existing coding agents are wrong. Many of them already include tools, memory, hooks, planning, MCP servers, subagents, or workflow extensions.

The difference is architectural emphasis.

Where many agents begin with an LLM-centered loop and attach structure around it, Photon begins with a dual-state runtime and asks the LLM to inhabit the exploratory side of that system. The result should be an agent whose important facts are inspectable, whose plans can be typed, whose actions can be audited, and whose failures can reopen the reasoning process with evidence.

## Roadmap

### Phase 1: Wave / Particle IR

MVP implemented: typed exploratory hypotheses, candidate plans, operations, commitments, verification status, and evidence records.

### Phase 2: State Transition Ledger

MVP implemented: local JSON ledger records expansions, collapse decisions, commitments, executions, verification results, reopen events, final summaries, and evidence.

### Phase 3: Verified Execution Runtime

MVP partially implemented: safe reads, dry-run writes, allowlisted commands, `git diff`, unified diff patch validation/application through policy, and evidence capture. LSP, tree-sitter, test-runner adapters, richer policy engines, and rollback workflows are planned.

### Phase 4: CLI Dual-State UX

MVP implemented: lifecycle commands, `wave inspect`, candidate collapse from the latest Wave State, verbose ledger views, transition listing, and staged `run` output.

### Phase 5: DeepSeek Model Adapters

MVP implemented: deterministic mock mode by default and typed DeepSeek Wave expansion parsing. Live HTTP remains optional behind the `deepseek-http` feature. Prompt/protocol hardening is planned.

### Phase 6: Plugin And Workflow System

Support repeatable workflows, domain-specific tools, project policies, and external integrations without turning the model into a hidden control plane.

## Developer Quickstart

Photon is a Rust-based CLI/runtime.

From a fresh checkout, run the safe end-to-end demo, inspect the generated ledger, and run tests:

```bash
cargo run -- run "example task"
cargo run -- ledger show
cargo test
```

The demo writes its local ledger to `.photon/ledger.json` by default. The runtime is intentionally conservative in this MVP: writes and patches do not mutate files unless `.photon/config.json` explicitly disables dry-run and allowlists the affected paths.

Create or inspect local runtime policy:

```bash
cargo run -- config init
cargo run -- config show
```

The optional `.photon/config.json` file supports `dry_run`, `allowed_commands`, and `writable_paths`. If the file is missing, Photon uses safe defaults: dry-run enabled, no allowed shell commands, and no writable paths.

Validate a unified diff patch without mutating files:

```bash
cargo run -- particle apply-patch change.patch
```

Patch application uses `git apply --check` first. Real mutation requires `dry_run: false` plus writable paths in `.photon/config.json` that cover every file touched by the patch.

Inspect the dual-state lifecycle in human-readable form:

```bash
cargo run -- wave inspect
cargo run -- wave collapse
cargo run -- ledger show --verbose
cargo run -- ledger transitions
```

`wave inspect` shows candidate ids, titles, operations, expected evidence, and risks from the latest Wave State. `wave collapse` can select from the latest Wave State without passing a JSON file; provide a candidate id to choose a specific plan.

Release-candidate docs and examples:

- [docs/MVP.md](docs/MVP.md): MVP scope, architecture, safety model, limitations, and release checks.
- [examples/basic-run.md](examples/basic-run.md): minimal end-to-end run.
- [examples/ledger-walkthrough.md](examples/ledger-walkthrough.md): ledger inspection flow.
- [examples/patch-workflow.md](examples/patch-workflow.md): dry-run and explicit real patch workflow.

Core modules:

- `src/domain.rs`: typed Wave/Particle IR, operations, evidence, verification, and ledger records.
- `src/config.rs`: local runtime policy config with safe defaults.
- `src/lifecycle.rs`: Expand -> Collapse -> Commit -> Execute -> Verify -> Reopen / Finalize.
- `src/runtime.rs`: Particle runtime boundary for safe reads, dry-run writes/patches, guarded commands, git diff, and evidence recording.
- `src/ledger.rs`: append/list/get, JSON serialization, loading, saving, and summary.
- `src/model.rs`: `WaveExplorer`, `MockModelAdapter`, and `DeepSeekModelAdapter`.
- `src/cli.rs`: clap command surface.

Useful maintainer checks:

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

Model behavior:

- With no `DEEPSEEK_API_KEY`, Photon uses the deterministic mock adapter.
- Set `DEEPSEEK_API_KEY` to use the DeepSeek adapter path.
- Build with `--features deepseek-http` to enable the optional live HTTP call.
- Optional environment variables: `DEEPSEEK_API_ENDPOINT` and `DEEPSEEK_MODEL`.

## MVP Status

Implemented now:

- Typed Wave State and Particle State objects.
- End-to-end demo lifecycle through a ledgered, safe runtime.
- JSON ledger persistence.
- Local JSON runtime policy config with safe defaults.
- Safe runtime operations for file reads, dry-run writes, allowlisted commands, git diff capture, unified diff patch validation/application under policy, and evidence recording.
- CLI commands for `wave`, `particle`, `ledger`, `config`, and `run`.
- Human-readable Wave inspection, verbose ledger views, transition listing, and staged run output.
- Deterministic mock model mode plus typed DeepSeek Wave expansion parsing.
- Focused integration tests.

Intentionally safe/simulated:

- File writes are dry-run simulated by default.
- Patch application validates with `git apply --check`; by default it records evidence without mutating files.
- Shell commands are denied unless allowlisted in runtime configuration.
- The default model path is deterministic mock exploration when no `DEEPSEEK_API_KEY` is configured.
- Live DeepSeek HTTP calls are optional and isolated behind the `deepseek-http` feature.

Planned:

- Reviewable rollback points for real patch application.
- Richer project policy configuration and per-operation authorization UX.
- Stronger model-output protocols and repair loops.
- LSP/tree-sitter/test-runner adapters.
- Interactive UX for selecting candidates and inspecting evidence.
- Production autonomous coding-agent workflows after the runtime boundary is mature.

## Contributing

Photon is for developers who care about agents as systems, not just prompts:

- coding-agent builders
- systems engineers
- AI researchers
- CLI designers
- language-tooling hackers
- open-source maintainers who want auditable automation

Useful early contributions include:

- IR design proposals
- ledger schema experiments
- CLI interaction sketches
- runtime permission models
- verification adapters
- LSP and tree-sitter integration ideas
- DeepSeek adapter prototypes
- examples of tasks that break LLM-monolithic agents

If the current generation of agents feels powerful but too blurry, Photon is an invitation to sharpen the boundary between imagination and execution.

## License

Photon is released under the MIT License. See [LICENSE](LICENSE).
