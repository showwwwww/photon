# Patch Workflow

Photon can validate unified diff patches and, with explicit policy, apply them through the Particle runtime.

Default behavior is dry-run validation:

```bash
cargo run -- particle apply-patch change.patch
```

In dry-run mode, Photon:

- reads the patch file,
- checks affected paths for unsafe escapes,
- runs `git apply --check`,
- records patch size, validation output, and runtime evidence,
- does not mutate files.

To allow real patch application, create a local policy file:

```bash
cargo run -- config init
```

Edit `.photon/config.json` deliberately:

```json
{
  "dry_run": false,
  "allowed_commands": [],
  "writable_paths": ["src"]
}
```

Then run:

```bash
cargo run -- particle apply-patch change.patch
```

Real application still requires every touched file to be inside an allowlisted writable path. After a successful application, Photon captures `git diff` evidence in the ledger.

Return to safe defaults by setting:

```json
{
  "dry_run": true,
  "allowed_commands": [],
  "writable_paths": []
}
```

This workflow is intentionally reviewable and local. It is not a production rollback system yet.
