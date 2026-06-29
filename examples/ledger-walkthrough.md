# Ledger Walkthrough

Photon records lifecycle events and evidence in a local Particle ledger. The default path is:

```text
.photon/ledger.json
```

Start with a fresh demo run:

```bash
cargo run -- run "ledger walkthrough task"
```

Show the concise ledger summary:

```bash
cargo run -- ledger show
```

Typical fields:

- `ledger`: ledger id
- `transitions`: number of recorded lifecycle transitions
- `evidence`: number of evidence records
- `latest transition`: most recent lifecycle event
- `latest verification`: latest verification status

Show recent transitions and evidence:

```bash
cargo run -- ledger show --verbose
```

List all transitions in order:

```bash
cargo run -- ledger transitions
```

Export JSON for machines:

```bash
cargo run -- ledger export
```

The human views are for review. `ledger export` is the stable machine-readable path for scripts and future tooling.
