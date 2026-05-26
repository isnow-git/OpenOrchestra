# Contributing to OpenOrchestra

Thank you for your interest in OpenOrchestra. This document describes how to set up your environment, propose changes, and follow the project's conventions.

Bug reports, design questions, and architectural critique are welcome alongside feature requests.

---

## Code of Conduct

This project follows the [Contributor Covenant Code of Conduct](CODE_OF_CONDUCT.md). By participating, you agree to uphold it.

---

## Ways to contribute

There are several useful ways to help, beyond writing code:

- **Open an issue** describing a bug, a design concern, or a question about a decision in the codebase.
- **Discuss an ADR** — Architecture Decision Records live in [`docs/adr/`](docs/adr/). If you disagree with one, open an issue referencing it.
- **Improve documentation** — typos, unclear explanations, missing examples.
- **Suggest a benchmark or evaluation** — this project tracks cost and quality; new measurement ideas are valuable.
- **Submit a pull request** — see below for the workflow.

---

## Development environment

### Prerequisites

- **Rust** 1.94 or newer (pinned via [`rust-toolchain.toml`](rust-toolchain.toml); installed automatically by [rustup](https://rustup.rs) on first `cargo` invocation)
- **Docker** and **Docker Compose** (for Redis, Qdrant, and other local services)
- **[Ollama](https://ollama.com)** for the default local provider (recommended for development — most examples and integration tests assume it is available)
- **Git** with your real name and email configured

API keys for cloud providers (Anthropic, OpenAI) are optional. Only tests and examples that explicitly target those providers require them; they are skipped automatically when no key is set.

### Recommended toolchain components

```bash
rustup component add rustfmt clippy
rustup component add rust-src   # useful for some IDEs
```

### Setting up

```bash
git clone https://github.com/isnow-git/openorchestra.git
cd openorchestra

# Start supporting services (Redis, Qdrant)
docker compose up -d

# Copy the example env file and configure at least one provider
cp .env.example .env
# then edit .env:
#   - For local-only development: set OLLAMA_HOST (default: http://localhost:11434)
#     and run `ollama pull llama3.1:8b`
#   - For cloud testing: also set ANTHROPIC_API_KEY and/or OPENAI_API_KEY

# Build everything
cargo build --workspace

# Run all tests
cargo test --workspace
```

### Running examples

```bash
cargo run --example 01_summarize_minimal
```

---

## Project structure

OpenOrchestra is a Cargo workspace. Each crate has a single responsibility and a stable public API surface.

```
openorchestra/
├── crates/              # library crates (the actual product)
│   ├── core/
│   ├── planner/
│   ├── retrieval/
│   ├── llm/
│   ├── cache/
│   ├── executor/
│   └── observability/
├── examples/            # runnable demonstrations of the crates
├── docs/                # architecture, ADRs, roadmap
├── .github/             # CI workflows, issue templates
└── docker-compose.yml   # local development services
```

When adding a new crate, follow the existing naming convention: `openorchestra-<name>` for the crate name in `Cargo.toml`, and `openorchestra_<name>` for imports.

---

## Branching and workflow

OpenOrchestra uses a simple, trunk-based workflow.

- `main` is the always-deployable branch. All work merges into it via pull request.
- Feature branches are named `<type>/<short-description>`, for example:
  - `feat/semantic-cache`
  - `fix/router-fallback-bug`
  - `docs/adr-006-cache-strategy`
  - `refactor/planner-trait`

### Branch types

| Prefix | Used for |
|---|---|
| `feat/` | New functionality |
| `fix/` | Bug fixes |
| `docs/` | Documentation only |
| `refactor/` | Code change that neither fixes a bug nor adds a feature |
| `perf/` | Performance improvement |
| `test/` | Adding or improving tests |
| `chore/` | Tooling, CI, dependencies |

---

## Commit conventions

This project uses [Conventional Commits](https://www.conventionalcommits.org/). The format is:

```
<type>(<scope>): <short description>

[optional body]

[optional footer]
```

### Examples

```
feat(planner): add DAG topological sort for parallel execution

fix(llm): retry on transient 5xx errors with exponential backoff

docs(adr): add ADR-007 explaining the choice of actix-web for examples

refactor(cache): extract eviction policy into its own trait

perf(retrieval): cache embeddings for repeated chunks within a request
```

### Rules

- Use the **imperative mood**: "add" not "added" or "adds".
- Keep the subject line under 72 characters.
- Capitalize the first letter of the description.
- Do not end the subject with a period.
- For multi-paragraph bodies, separate paragraphs with a blank line.

### Scopes

Common scopes match the crate names: `core`, `planner`, `retrieval`, `llm`, `cache`, `executor`, `observability`. Use `repo` or `ci` for cross-cutting changes.

---

## Pull requests

### Before opening a PR

Run the full local check suite:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

These exact commands run in CI; passing them locally avoids round-trips.

### PR description

Every pull request should answer three questions:

1. **What does this change?** A one-paragraph summary.
2. **Why is this change needed?** Link to an issue, ADR, or roadmap milestone.
3. **How should a reviewer verify it works?** Steps, expected output, or screenshots.

A pull request template is provided in [`.github/pull_request_template.md`](.github/pull_request_template.md).

### Review and merge

- All PRs require at least one approving review before merging.
- Squash-merge is preferred for clean history; the squash commit message should follow Conventional Commits.
- Large PRs (>400 lines changed) are discouraged. Split them when reasonable.

---

## Coding conventions

### Formatting

Always run `cargo fmt` before committing. The configuration is in [`rustfmt.toml`](rustfmt.toml).

### Linting

Code must pass `cargo clippy --workspace --all-targets -- -D warnings`. If a lint must be ignored, suppress it locally with a justification comment:

```rust
// Reason: this allocation is intentional for the cache eviction path.
#[allow(clippy::needless_collect)]
let evicted: Vec<_> = ...;
```

### Documentation

- All public items in library crates must have doc comments.
- Doc comments use `///` (not `//!` except for crate- and module-level docs).
- Examples in doc comments must compile (`cargo test --doc` runs them).

### Errors

- Use [`thiserror`](https://docs.rs/thiserror) for library error types.
- Use [`anyhow`](https://docs.rs/anyhow) in `examples/` and tests only.
- Never use `unwrap()` or `expect()` outside of tests and examples, except where a panic is genuinely unrecoverable and the reason is documented in a comment.

### Async

- All I/O is async on `tokio`.
- Public async functions must be cancellation-safe unless documented otherwise.
- Avoid blocking calls inside async contexts; use `tokio::task::spawn_blocking` if necessary.

---

## Testing

### Unit tests

Live next to the code they test, inside `#[cfg(test)] mod tests` blocks.

### Integration tests

Live in each crate's `tests/` directory and test the crate's public API.

### Workspace-level tests

End-to-end tests that exercise multiple crates live in `tests/` at the workspace root.

### Running specific tests

```bash
cargo test -p openorchestra-planner          # one crate
cargo test --workspace router                # by name pattern
cargo test --workspace --test integration_*  # by file pattern
```

---

## Documentation

This project distinguishes three kinds of documentation:

1. **Rustdoc** — in-code, for every public API. Built with `cargo doc --open`.
2. **Architecture docs** — in [`docs/architecture/`](docs/architecture/), describe how things work and why.
3. **ADRs** — in [`docs/adr/`](docs/adr/), record decisions and their rationale.

When a change affects an architectural decision, add or update an ADR in the same pull request.

---

## Reporting bugs

Open an issue using the [bug report template](.github/ISSUE_TEMPLATE/bug_report.md). Include:

- A minimal reproduction (a small snippet, not a whole repo).
- Expected vs. actual behavior.
- Environment: Rust version, OS, relevant feature flags.
- Cost or token impact if relevant (this project is cost-sensitive).

---

## Proposing significant changes

Anything that affects a public API, introduces a new dependency, or changes the system architecture should start as either:

- An **issue** tagged `discussion`, or
- A **draft ADR** in `docs/adr/`.

This avoids long, hard-to-merge pull requests built on assumptions that get challenged late.

---

## Questions

If you are unsure whether something belongs in an issue, an ADR, or a PR, open an issue and ask. There is no wrong question.
