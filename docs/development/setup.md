# Development setup

This document covers everything needed to build, test, and run
OpenOrchestra locally.

## Prerequisites

| Tool | Minimum version | Purpose |
|---|---|---|
| Rust | 1.94 | Toolchain (pinned via `rust-toolchain.toml`) |
| Cargo | bundled with Rust | Build system |
| Docker | recent | Redis and Qdrant for local infrastructure |
| Docker Compose | v2+ | Orchestrating the local services |
| Git | recent | Version control |

For LLM providers, at least one of:

- **[Ollama](https://ollama.com)** installed natively on the host (recommended
  for local development — direct GPU access, no containerization overhead).
- An API key for **Anthropic** or **OpenAI** (configured via `.env`,
  see [providers](../providers/index.md)).

## First-time setup

```bash
# 1. Clone the repository
git clone https://github.com/isnow-git/openorchestra.git
cd openorchestra

# 2. The Rust toolchain is pinned and will be installed automatically
#    by rustup on first `cargo` invocation. No manual step required.

# 3. Start the local infrastructure (Redis + Qdrant)
docker compose up -d

# 4. Verify the services are healthy
docker compose ps
#    Both `openorchestra-redis` and `openorchestra-qdrant` should report (healthy).

# 5. (Optional) Install Ollama and pull a model
#    Follow https://ollama.com for installation, then:
ollama pull llama3.1:8b
```

## Verifying the build

```bash
# Format check
cargo fmt --check

# Lints (treats warnings as errors)
cargo clippy --workspace --all-targets --all-features -- -D warnings

# Build all crates
cargo build --workspace

# Run all tests
cargo test --workspace
```

All four commands should succeed on a clean clone. If any fail on a fresh
checkout, that is a bug — please open an issue.

## Project layout reference

```
openorchestra/
├── Cargo.toml              workspace root with shared deps, lints, profiles
├── Cargo.lock              committed
├── rust-toolchain.toml     pinned Rust version
├── rustfmt.toml            formatter rules
├── clippy.toml             lint thresholds
├── docker-compose.yml      Redis + Qdrant
├── README.md               project overview
├── docs/                   documentation (you are here)
├── crates/                 library crates (see architecture/crates.md)
└── .github/                CI workflows and issue/PR templates
```

## Common tasks

### Running an example

```bash
cargo run --example 01_summarize_minimal
```

Examples live in `crates/examples/examples/`. See
[architecture/crates.md § examples](../architecture/crates.md#examples-non-published)
for the planned set.

### Running tests for a single crate

```bash
cargo test -p openorchestra-core
cargo test -p openorchestra-llm --features ollama
```

### Stopping the local infrastructure

```bash
docker compose down          # stops containers, preserves data
docker compose down -v       # stops AND wipes data volumes
```

### Switching Rust toolchain versions

You should not need to — the toolchain is pinned. If a Cargo command
warns about a toolchain mismatch, run `rustup show` to verify that the
pinned version (currently 1.94.0) is installed; rustup will install it
automatically the next time you `cargo build`.

## Troubleshooting

### Build fails with "edition 2024 is unstable"

Your Rust toolchain is older than the pinned version. Run:

```bash
rustup update
```

`rustup` should then pick up the pinned `rust-toolchain.toml` and install
1.94.0 automatically on the next `cargo` invocation.

### `cargo fmt --check` fails on a fresh clone (Windows)

Git on Windows may have converted line endings from LF to CRLF on
checkout. The repo's `.gitattributes` forces LF, but if your global
config overrides it, run:

```bash
git config core.autocrlf false
git config core.eol lf
git rm --cached -r .
git reset --hard
```

This re-checks the working tree with the correct endings.

### Docker Compose says `(unhealthy)` for Qdrant

The Qdrant health check uses `wget` against `/readyz`. If you see
unhealthy status, check the logs:

```bash
docker compose logs qdrant
```

A common cause is the data volume being corrupted from a previous run.
A clean slate fixes it:

```bash
docker compose down -v
docker compose up -d
```

### Port conflict on 6379 (Redis) or 6333/6334 (Qdrant)

You probably have another service using those ports. Create a
`docker-compose.override.yml` next to the main file to remap them
locally — the override is gitignored and stays on your machine:

```yaml
services:
  redis:
    ports:
      - "127.0.0.1:16379:6379"
  qdrant:
    ports:
      - "127.0.0.1:16333:6333"
      - "127.0.0.1:16334:6334"
```

You will then need to point your `.env` (when API key configuration is
introduced) at the new ports.

## See also

- [Workflow](workflow.md) — branch, commit, and PR conventions.
- [Architecture overview](../architecture/overview.md) — the big picture.
