# ADR-0000: Use Architecture Decision Records

- **Status**: Accepted
- **Date**: 2026-05-25
- **Deciders**: @isnow-git

## Context and problem statement

OpenOrchestra is being built in public as a portfolio project, with significant
architectural decisions being made early — the library-first stance, the
multi-provider LLM abstraction, the workspace structure, the toolchain policy.
Each of these decisions has alternatives that were seriously considered and
specific reasons for being chosen. Without a record of those reasons, three
problems will appear:

- Future contributors (including the author six months later) will not know
  why a given choice was made, will be tempted to reverse it on a whim, or
  will redo the same analysis from scratch.
- Reviewers and recruiters reading the repository will see *what* was built
  but not *how it was reasoned about*, missing the most valuable signal a
  portfolio can provide.
- Decisions made implicitly tend to drift. Without an explicit record, the
  project's stated design can diverge silently from its actual behavior.

A formal decision-record process addresses all three.

## Decision

Adopt Architecture Decision Records (ADRs), stored as numbered Markdown
files in `docs/adr/`, to document every architecturally significant decision.
Use a hybrid format derived from MADR with mandatory "Alternatives considered"
and "Consequences" sections.

## Rationale

- **ADRs are a well-established practice.** They have been used at scale at
  AWS, ThoughtWorks, Spotify, Microsoft, and many open-source projects.
  Adopting them signals familiarity with mature engineering culture.
- **Markdown files in the repo travel with the code.** Unlike a wiki or a
  Confluence page, they are versioned, reviewable in pull requests,
  greppable, and present in clones. They cannot become stale relative to
  the code in the way external documentation does.
- **The "Alternatives considered" requirement forces honesty.** It is easy
  to write a decision document that reads like a justification after the
  fact. Listing what was rejected and why prevents that, and is precisely
  the signal a senior engineer looks for when reading a project.
- **Sequential numbering creates a navigable history.** ADRs are never
  edited after acceptance (only superseded by new ones), so the directory
  becomes a chronological record of architectural evolution.
- **The cost is low.** A well-written ADR takes 20-40 minutes. The cost
  of *not* having one shows up months later, when nobody remembers why a
  choice was made.

## Alternatives considered

### Option A: No formal decision record, decisions documented in commit messages

- **Pros**: Zero overhead, decisions naturally accompany the code that
  implements them.
- **Cons**: Commit messages are not discoverable. Nobody reads commit
  history to understand "why is this a workspace and not a single crate?".
  Decisions become invisible.
- **Why rejected**: Discoverability is the whole point. A decision that
  cannot be found is a decision that does not exist for future readers.

### Option B: A single `docs/decisions.md` file with all decisions in one place

- **Pros**: One file to read, easy to navigate.
- **Cons**: Becomes unwieldy past 5-10 decisions. No clear ordering by
  date or numbering. Hard to reference a specific decision by stable URL.
  Encourages editing past decisions in place, erasing history.
- **Why rejected**: The append-only, one-file-per-decision pattern is
  precisely what makes ADRs valuable. Merging everything into one file
  loses that property.

### Option C: GitHub Discussions or wiki for design conversations

- **Pros**: Built-in commenting, more discoverable to non-contributors.
- **Cons**: Lives outside the repository, can be wiped or moved, not
  versioned with code, no way to enforce that a decision is documented
  before code is merged.
- **Why rejected**: Decisions must travel with the code. Anything else
  rots.

### Option D: Use the strict original Michael Nygard format

- **Pros**: Extremely concise (Context / Decision / Consequences only),
  the canonical and most-recognized template.
- **Cons**: Too minimal for a portfolio project. The lack of an
  "Alternatives considered" section means the reasoning is opaque to
  outside readers — they see what was chosen but not what was rejected.
- **Why rejected**: The format is optimized for internal team use where
  context is shared. For a public project demonstrating engineering
  thinking, more structure helps.

## Consequences

### Positive

- New contributors can read `docs/adr/` to understand the project's
  philosophy before touching the code.
- Architectural drift is detectable: if the code stops matching an ADR,
  the ADR must be superseded with a justification.
- The ADR directory itself becomes a strong portfolio signal — the
  presence of well-written ADRs is rare in junior/early-career projects.

### Negative / trade-offs

- Each significant decision incurs a 20-40 minute writing cost.
- There is a temptation to over-document — to write ADRs for choices
  that do not deserve them. This must be actively resisted (see the
  "When to write an ADR" section of [`README.md`](README.md)).
- ADRs require discipline to keep up to date. A stale ADR is worse than
  no ADR.

### Follow-up actions

- ADR-0001 through ADR-0005 are written in the same pull request as
  this one, to retroactively document the decisions already made.
- The ADR template ([`template.md`](template.md)) is provided to
  standardize future entries.
- Future PRs that introduce architecturally significant changes must
  include a corresponding ADR.

## References

- Michael Nygard's original 2011 article: *Documenting Architecture Decisions*
- MADR (Markdown Any Decision Records) project: <https://adr.github.io/madr/>
- ThoughtWorks Technology Radar: ADRs listed as "Adopt" since 2018
