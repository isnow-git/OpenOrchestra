# ADR-0005: Hybrid issue tracking

- **Status**: Accepted
- **Date**: 2026-05-25
- **Deciders**: @isnow-git

## Context and problem statement

GitHub issues can be organized in two complementary ways: through **labels**
attached to the issue itself, and through **custom fields** on a GitHub
Project board. Both can express the same information (priority, status,
type, area), and many projects duplicate that information across the two,
leading to drift and inconsistency.

OpenOrchestra needs a single, consistent system that:

- Makes issues filterable from the GitHub issue list (which uses labels).
- Supports planning, prioritization, and progress tracking on a board.
- Avoids duplicating the same axis in two places.
- Is light enough to maintain solo.

## Decision

Use a **hybrid approach**:

- **Labels** carry the *intrinsic* attributes of an issue — what kind of
  work it is and which subsystem it touches. These are stable across
  the lifecycle of the issue.
- **Project board custom fields** carry the *positional* attributes —
  current priority, current status, the milestone of execution. These
  change as the work progresses.

Concretely:

| Axis | Lives in | Why |
|---|---|---|
| Kind (bug, feature, refactor, docs, chore, perf, test) | Label (`kind:`) | Intrinsic, never changes once set |
| Area (core, planner, retrieval, llm, cache, executor, observability, examples, ci, docs, repo) | Label (`area:`) | Intrinsic, sometimes refined |
| Status (Backlog, Ready, In Progress, In Review, Done, Blocked) | Project field | Changes daily |
| Priority (Critical, High, Medium, Low) | Project field | Changes as work re-prioritizes |
| Effort (XS, S, M, L) | Project field | Estimation, subject to revision |
| Milestone | GitHub native milestone | One-shot per release cycle |

## Rationale

- **No duplication, no drift.** Each axis lives in exactly one place.
  There is no `priority:high` label to keep in sync with a "High"
  field on the board.
- **Labels stay searchable.** The kind/area attributes are exactly the
  ones a contributor wants when scanning the issue list ("show me all
  open `feature` issues affecting `llm`"). Labels are the right primitive
  for that.
- **The board owns motion.** Status, priority, and effort are properties
  of how work is being managed *right now*. They belong on a Kanban-style
  surface that supports drag-and-drop and column views.
- **Solo-friendly.** A team of one cannot maintain three parallel
  tracking systems. Two — labels for stable attributes, board for
  positional ones — is the lightest viable structure.

## Alternatives considered

### Option A: Everything in labels (no project board)

- **Pros**: Labels are filterable from the standard GitHub issue list,
  no second tool to learn.
- **Cons**: No board view. No drag-and-drop progress tracking. Priority
  changes require label swaps, which clutter the issue's activity
  history. Estimation has no natural representation.
- **Why rejected**: Misses the planning affordances that a board provides
  for free.

### Option B: Everything in the project board (minimal labels)

- **Pros**: One source of truth. Everything visible in one view.
- **Cons**: GitHub's standard issue list does not show project-board
  fields prominently. Filtering by kind or area from the issue list
  becomes awkward. Contributors who land on the issue list — the
  default GitHub entry point — see less context.
- **Why rejected**: Loses the discoverability of labels for intrinsic
  attributes.

### Option C: Full duplication (both labels and project fields for everything)

- **Pros**: Both views are fully populated.
- **Cons**: Inevitable drift. A priority bumped on the board and not on
  the label, or vice versa, is silent inconsistency. Doubles the
  maintenance cost. Tooling does not auto-sync the two.
- **Why rejected**: The drift problem is unsolvable without automation,
  and automation for a solo project is overkill.

### Option D: External tracker (Linear, Jira, etc.)

- **Pros**: Richer features, better reporting.
- **Cons**: Issues live outside GitHub. Cross-references in PRs and
  commits become opaque. Onboarding cost for contributors. Defeats
  the "all decisions and tracking in the repo" principle.
- **Why rejected**: External tools rot. GitHub-native tracking travels
  with the repository.

## Consequences

### Positive

- Each issue has a clear set of intrinsic labels at creation time. No
  one has to ask "what priority is this?" at the labeling stage.
- The board can be rearranged freely without touching labels, and the
  issue list stays clean.
- Reports of "open features in `llm`" or "all bugs in `cache`" are
  one-click filters.

### Negative / trade-offs

- Contributors must learn that priority and status are *not* labels.
  Documented in CONTRIBUTING.
- Issues opened by external contributors via the issue form get labels
  applied automatically (via the form's structure), but the board
  fields must be set manually. This is documented in the bug/feature
  request templates.
- Querying across the two systems (e.g. "all High priority features in
  `cache`") requires GitHub's project board filter — slightly less
  ergonomic than a pure label query.

### Follow-up actions

- The full label palette is documented in CONTRIBUTING.md and seeded
  via the repository's initial label configuration.
- The Project board columns and custom fields are configured at
  <https://github.com/isnow-git/openorchestra/projects>.
- Issue templates (bug report, feature request) include `kind:` and
  `area:` labels by default to lower the cost of creating an
  issue correctly.

## References

- GitHub Projects (v2) documentation:
  <https://docs.github.com/en/issues/planning-and-tracking-with-projects>
- "Issue labels best practices", a recurring discussion across mature
  OSS projects (no single canonical source; the consensus is that
  intrinsic vs positional separation is the cleanest model).
