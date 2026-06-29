# Basic Run

This example demonstrates the smallest Photon MVP loop: create Wave candidates, collapse one into a Particle commitment, execute through the safe runtime, verify, finalize, and inspect the ledger.

Run:

```bash
cargo run -- run "example task"
```

Expected shape of the output:

```text
Photon run
stage: Expand
  wave: 2 candidate plan(s)
stage: Collapse
  selected candidate: <uuid>
stage: Commit
  commitment: <uuid>
stage: Execute
  operations: 1
stage: Verify
  verification: Passed
stage: Finalize
Photon run completed
verification: Passed
ledger: .photon/ledger.json
message: Finalized with passing verification evidence.
```

Inspect the ledger:

```bash
cargo run -- ledger show
```

The default run uses the deterministic mock model when `DEEPSEEK_API_KEY` is not set. Runtime defaults are conservative, so the demo records evidence without requiring filesystem mutation or shell execution.
