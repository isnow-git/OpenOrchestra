# Contribution workflow

This document describes the per-issue workflow used for OpenOrchestra. The
workflow is deliberately strict; the discipline is the point.

For the rationale behind the tracking conventions, see
[ADR-0005](../adr/0005-hybrid-issue-tracking.md).

## End-to-end flow

```
issue created
    │
    ▼
labels applied (kind:, area:)             ◄── intrinsic, never changes
    │
    ▼
assigned + moved to "In Progress"          ◄── on the Project board
    │
    ▼
Priority set on the board         ◄── positional, may change
    │
    ▼
branch created: <type>/<short-description>
    │
    ▼
commits using Conventional Commits
    │
    ▼
local checks pass: fmt, clippy, build, test
    │
    ▼
push, open PR with structured description
    │
    ▼
PR moved to "In Review"
    │
    ▼
CI green, review complete
    │
    ▼
squash and merge
    │
    ▼
issue auto-closes via "Closes #N"
```

## Branch naming

Branches use the same prefix as the Conventional Commit type of the work:

| Branch prefix | Used for | Example |
|---|---|---|
| `feat/` | New features | `feat/ollama-provider` |
| `fix/` | Bug fixes | `fix/cache-eviction-race` |
| `refactor/` | Behavior-preserving restructuring | `refactor/extract-router-builder` |
| `docs/` | Documentation only | `docs/fix-github-username-references` |
| `chore/` | Tooling, CI, build config | `chore/docker-compose-infra` |
| `perf/` | Performance improvements | `perf/avoid-tokenization-roundtrip` |
| `test/` | Tests only | `test/add-cache-property-tests` |

Branch names are kebab-case after the prefix and short — three or four
words at most. The full intent lives in the issue and commit message.

## Commit messages: Conventional Commits

Every commit follows the [Conventional Commits](https://www.conventionalcommits.org/)
format:

```
<type>(<scope>): <short summary in lowercase, no trailing period>

<longer body explaining what and why, wrapped at ~72 characters>

<optional: BREAKING CHANGE: ... description>
<optional: Closes #N>
```

### Allowed types

| Type | Meaning |
|---|---|
| `feat` | A new feature or capability |
| `fix` | A bug fix |
| `refactor` | A change that preserves behavior |
| `docs` | Documentation only |
| `chore` | Tooling, dependencies, repo config |
| `perf` | A performance improvement |
| `test` | Adding or restructuring tests |

### Scope

The scope is usually the affected crate or area (matching the `area:`
labels):

```
feat(llm): add streaming support to the Ollama provider
fix(cache): correct TTL calculation off-by-one
chore(ci): add a clippy job to the workflow
docs(readme): clarify the prerequisites section
```

For repo-wide changes that do not belong to a single crate, use `repo`:

```
chore(repo): add docker-compose.yml for Redis and Qdrant
```

### Linking issues

Use `Closes #N` (or `Fixes #N` for bugs) in the commit body to auto-close
the issue when the PR is merged. Multiple issues are listed one per line:

```
Closes #12
Closes #13
```

## Local checks before pushing

The following must all pass locally before pushing:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace
cargo test --workspace
```

Running these locally avoids burning through CI cycles fixing trivial
issues that should have been caught beforehand.

## Pull request structure

Every PR description follows this structure:

```markdown
# What

Brief statement of what this PR changes (1-3 sentences).

# Why

The reason this change is needed (linked to an issue if applicable).

# How to verify

Concrete steps a reviewer can run to validate the change.

# Out of scope (optional)

What was intentionally NOT done in this PR, with brief justification.

Closes #N
```

This structure makes it possible to review the PR with full context
without having to open the issue.

## Project board hygiene

When working on an issue:

1. **Set Status to `In Progress`** when you start the branch.
2. **Set Status to `In Review`** when the PR is opened.
3. **Set Status to `Blocked`** if waiting on something external.
4. **Status moves to `Done` automatically** when the PR is merged
   (via `Closes #N`).

Priority and Effort fields are set at issue creation and refined as
understanding evolves. They are positional and can change; that is fine.

## Merging

OpenOrchestra uses **squash and merge** exclusively. Settings:

- The squash commit's title is the PR title.
- The squash commit's body is the PR description (the structured one above).
- The source branch is auto-deleted after merge.

This keeps `main` linear and readable. The full per-commit history is
preserved in the PR's "Commits" tab if anyone ever needs it.

## See also

- [Setup](setup.md) — prerequisites and local environment.
- [CONTRIBUTING.md](../../CONTRIBUTING.md) — high-level entry point for
  external contributors.
