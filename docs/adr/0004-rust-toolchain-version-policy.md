# ADR-0004: Rust toolchain version policy

- **Status**: Accepted
- **Date**: 2026-05-25
- **Deciders**: @isnow-git

## Context and problem statement

Rust has six-week release cycles. Every release brings new language and
standard-library features, and some dependencies start requiring a recent
toolchain quickly (the `edition = "2024"` migration is a recent example).
OpenOrchestra needs a stated policy on:

- Which toolchain version is required to build the project.
- How the policy moves over time as new Rust versions are released.
- Whether a separate Minimum Supported Rust Version (MSRV) is tracked,
  potentially lower than the toolchain used in development.

This is not just bookkeeping: the policy directly affects which dependencies
can be used, what features the codebase can lean on, and how friendly the
project is to contributors with slightly out-of-date setups.

## Decision

OpenOrchestra pins its toolchain to **one minor version behind current
stable** at any given time, via a `rust-toolchain.toml` file at the
repository root. The MSRV equals the pinned toolchain — no separate, lower
MSRV is maintained.

As of this ADR, current stable is Rust 1.95; OpenOrchestra pins **1.94.0**.

The policy is reviewed on each Rust release. Bumping the pin requires:

- A passing CI run on the new version.
- An entry in the changelog or a dedicated PR.
- No deprecation of features the project relies on (rare).

## Rationale

- **"Stable minus one" balances freshness and tolerance.** Pinning to the
  absolute latest stable means anyone with a slightly stale `rustup`
  cannot build. Pinning too far back means leaving real ergonomic wins
  (let-else, GATs, async traits) on the table. One minor behind is the
  sweet spot.
- **Toolchain = MSRV simplifies CI and contributor experience.** Tracking
  a separate, lower MSRV would require a second CI job that builds with
  the older toolchain, plus discipline to avoid features added since.
  Without external downstream consumers today, that cost is not justified.
- **`rust-toolchain.toml` is enforced by `rustup`.** When a contributor
  clones the repo and runs `cargo build`, rustup downloads the pinned
  toolchain automatically. There is no "wrong version" failure mode.
- **The project already paid the cost of a bump.** During the initial
  setup, a transitive dependency (`hashbrown 0.17.1`) required edition
  2024 and Cargo 1.85+, breaking the original 1.83 pin. Bumping to 1.94
  resolved this. The lesson — and a key input to this policy — is that
  staying close to stable avoids these surprises.

## Alternatives considered

### Option A: Pin to absolute latest stable (always current)

- **Pros**: Maximum access to new features and standard-library
  improvements.
- **Cons**: Every six weeks, contributors with a stale rustup get a
  warning. Recently-released versions occasionally have regressions
  that take a point release to fix. CI agents may not have the new
  toolchain cached.
- **Why rejected**: The friction outweighs the marginal feature gain.
  One minor lag costs almost nothing in practice.

### Option B: Pin to a specific older "LTS-like" version, hold for a year

- **Pros**: Predictable. Contributors do not face toolchain bumps often.
- **Cons**: Rust does not have an LTS program — older versions accumulate
  known bugs and miss security-relevant compiler fixes. Dependencies
  drop support for older toolchains regularly (3-6 months is typical
  for popular crates).
- **Why rejected**: Holding still in a moving ecosystem just makes
  future upgrades more painful.

### Option C: Track a separate MSRV lower than the dev toolchain

- **Pros**: Allows downstream consumers on slightly older Rust to use
  OpenOrchestra. Standard practice for widely-used libraries
  (`serde`, `tokio` track formal MSRVs).
- **Cons**: Requires a second CI job, restraint to avoid newer features,
  and active testing against the older toolchain. Significant overhead.
- **Why rejected**: OpenOrchestra does not yet commit to a stability
  contract for downstream consumers. When that changes — and if MSRV
  becomes a real concern — this ADR will be superseded with a formal
  MSRV policy.

### Option D: No pin, let `rustup` default decide

- **Pros**: Nothing to maintain.
- **Cons**: Builds are non-deterministic across contributors. CI passes
  on one machine and fails on another for opaque reasons. Worst of all
  options for a project where reproducibility is valued.
- **Why rejected**: Obvious failure mode.

## Consequences

### Positive

- Contributors get the right toolchain automatically. `cargo build`
  works on any clean clone.
- The pinned version is documented in one place (`rust-toolchain.toml`)
  and visible in `git log` whenever it changes.
- CI does not need a matrix of Rust versions; a single job is enough.

### Negative / trade-offs

- New Rust features land in the project ~6 weeks after they ship to
  stable. Usually not a problem.
- The pin must be reviewed every Rust release. A forgotten review means
  drifting further behind over time.
- If a security CVE requires a specific patch level (e.g. 1.94.2 fixing
  a CVE), the policy requires an explicit bump rather than automatic
  uptake. This is acceptable for a non-production project.

### Follow-up actions

- The pin is set in `rust-toolchain.toml` at the repo root.
- Dependabot is configured for Cargo deps but does **not** auto-bump the
  toolchain. Toolchain bumps remain a manual decision.
- A `CHANGELOG.md` is not yet maintained (project is pre-1.0). When it
  is introduced, toolchain bumps will be noted there.

## References

- Rust release schedule:
  <https://forge.rust-lang.org/release/process.html>
- The `rust-toolchain.toml` reference:
  <https://rust-lang.github.io/rustup/overrides.html>
- `tokio`'s MSRV policy, as an example of a stricter regime:
  <https://github.com/tokio-rs/tokio#supported-rust-versions>
