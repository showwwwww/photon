# Photon MVP

Photon's MVP is a small, auditable Rust CLI/runtime that demonstrates the Wave/Particle split without claiming production autonomous coding capability.

The goal is to make the lifecycle inspectable:

- Wave State explores candidate plans.
- Particle State records commitments, runs safe runtime operations, verifies outcomes, and writes evidence to a ledger.
- The runtime owns filesystem mutation, shell execution, patch application, and evidence capture.

## What MVP Means

This MVP is release-candidate quality for demonstrating the architecture locally. It is not a production agent and does not try to hide engineering work behind chat.

Implemented in the MVP:

- Typed Wave and Particle domain objects.
- Deterministic mock Wave expansion.
- Optional DeepSeek Wave expansion parsing into typed JSON, with live HTTP behind the `deepseek-http` feature.
- Local Particle ledger at `.photon/ledger.json` by default.
- Runtime policy config at `.photon/config.json`.
- Safe runtime defaults: dry-run enabled, no allowed shell commands, no writable paths.
- Human-readable CLI inspection for Wave candidates and ledger transitions.
- Reviewable patch workflow using `git apply --check` before any real application.

## Architecture Overview

```text
Developer intent
  -> Expand: Wave State proposes candidate plans
  -> Collapse: select a candidate plan
  -> Commit: record the selected plan as a Particle commitment
  -> Execute: runtime performs safe operations under policy
  -> Verify: evidence determines pass/fail status
  -> Finalize or Reopen: ledger records the result
```

Important boundary: model output only creates Wave candidates. It does not mutate files. Particle execution is constrained by runtime policy and recorded as ledger evidence.

## Commands To Run

Safe end-to-end demo:

```bash
cargo run -- run "MVP release smoke test"
cargo run -- ledger show
```

Inspect Wave candidates:

```bash
cargo run -- wave expand "example task"
cargo run -- wave inspect
cargo run -- wave collapse
```

Inspect the ledger:

```bash
cargo run -- ledger show --verbose
cargo run -- ledger transitions
cargo run -- ledger export
```

Create and inspect local runtime policy:

```bash
cargo run -- config init
cargo run -- config show
```

Validate a patch without mutation:

```bash
cargo run -- particle apply-patch change.patch
```

## Safety Model

Default policy is conservative:

- `dry_run` defaults to `true`.
- `allowed_commands` defaults to an empty array.
- `writable_paths` defaults to an empty array.
- File writes are simulated while dry-run is enabled.
- Shell commands are denied unless explicitly allowlisted.
- Patch application validates with `git apply --check`; real application requires `dry_run: false` and writable paths covering every touched file.
- Paths with parent-directory escapes or absolute prefixes are rejected by runtime/config validation.
- Ledger evidence is persisted for runtime outcomes and verification results.

Example `.photon/config.json`:

```json
{
  "dry_run": true,
  "allowed_commands": [],
  "writable_paths": []
}
```

## Limitations

- Photon is not production-ready autonomous coding infrastructure.
- Rollback is a design goal, but full rollback workflows are not implemented.
- LSP, tree-sitter, dedicated test-runner adapters, and richer policy engines are planned.
- Live DeepSeek calls require `DEEPSEEK_API_KEY` and a build with `--features deepseek-http`.
- The mock adapter is intentionally deterministic and does not infer repository-specific edits.
- Human-readable CLI output is intentionally concise; no TUI exists yet.

## Release Checks

Before treating a change as MVP-ready, run:

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo run -- run "MVP release smoke test"
cargo run -- ledger show
```
