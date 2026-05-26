# ADR-0007: Structure of `OrchestratorError`

- **Status**: Accepted
- **Date**: 2026-05-26
- **Deciders**: @isnow-git

## Context and problem statement

`OrchestratorError` is the root error type for the workspace. After
several incremental PRs (#59 introducing source-chain variants, #60
adding a typed `BudgetExceeded(BudgetViolation)`, plus the original
scaffold's `Config(String)` and `Internal(String)`), the enum ended up
with three different variant shapes:

- **Source-bearing**: `Provider`, `Retrieval`, `Cache`, `Planner`,
  `Executor` — each wraps a boxed `std::error::Error` source for
  reachability through `Error::source()`.
- **Typed**: `BudgetExceeded(BudgetViolation)` — a structured payload
  the caller can pattern-match on.
- **Descriptive `String`**: `Config`, `Internal` — free-form text.

Two problems with leaving this unstructured:

- A future contributor adding a new error has no documented rule for
  which shape to pick. The temptation is to copy the easiest example
  (often the `String` one), which is the worst for downstream callers.
- `Internal(String)` is a catch-all. Catch-all variants tend to
  accumulate — every time a caller cannot be bothered to model the
  failure properly, `OrchestratorError::Internal("...".into())` is the
  path of least resistance. The result is an enum where the variant
  carries no useful structure and the message is the only signal.

Separately, `PlanError` (from PR #61) is an in-crate typed enum that
ended up boxed inside the source-bearing `Planner { source }` variant,
forcing downstream code that wants to react to a structural plan
defect to `downcast_ref::<PlanError>()` instead of pattern-matching at
the top level.

## Decision

`OrchestratorError` adopts a documented three-shape convention. Each
new variant must fit one of the three shapes, and the choice is driven
by a single question: *does the failure carry useful structure the
caller wants to react to?*

| Shape | When to use | Example |
|---|---|---|
| **Source-bearing** (`{ #[source] source: BoxedError }`) | The failure originates in another layer (external crate, OS, sibling subsystem) and the value of the error is its source chain — not its payload structure. | `Provider`, `Retrieval`, `Cache`, `Executor`, `Planner` (runtime planner failures). |
| **Typed** (`#[from] ConcreteError` with `#[error(transparent)]`) | The failure has a small, in-crate enum of distinct cases the caller wants to pattern-match. | `BudgetExceeded(BudgetViolation)`, `PlanInvalid(PlanError)`. |
| **Descriptive `String`** | The failure is, by nature, a description (missing env var, malformed config value). No source chain to preserve; no enum cases to switch on. | `Config(String)`. |

Concrete actions taken in this ADR's accompanying PR:

- **Remove `Internal(String)`.** A catch-all without structure is worse
  than no variant at all: it absorbs failures that should have been
  modeled. Genuinely-unreachable code paths use `unreachable!()` or
  `unwrap()`-style guards documented at the call site (subject to the
  workspace lints). Failures that need a new category get a new
  source-bearing or typed variant — the cost of adding one is low and
  the discipline is the point.

- **Promote `PlanError` to a typed `PlanInvalid` variant.** Structural
  plan-validation failures are exactly the case the typed shape is for
  (a small in-crate enum, callers want to pattern-match). The existing
  `Planner { source }` stays for *non-structural* planner failures (an
  LLM call from a dynamic planner failing, a configuration error in
  the planner setup, etc.). The two co-exist because they answer
  different questions.

## Rationale

- **The three shapes are not arbitrary.** Each maps to one of three
  distinct payload semantics: "chain of foreign causes", "enum of
  in-crate cases", "human-readable description". A new failure must
  fit one of those three; if it does not, the type system is being
  used wrong.
- **Removing the catch-all is the only way to keep the discipline.**
  Every junior project that has a `Misc` or `Other` variant ends up
  reaching for it. Forcing the contributor to pick a real shape is
  what makes the error type useful for callers.
- **Typed variants are cheap to add when the structure is genuine.**
  `BudgetViolation` showed the pattern: a small enum with `{ limit,
  actual }` payloads gives the executor and observability layer
  enough information to log a structured event. `PlanError` has the
  same shape (per-axis variants with structured payloads), so it
  belongs in the same shape.
- **Source-bearing variants keep their value.** They are not a
  fallback for "I didn't bother to model this"; they are the right
  shape when the failure crosses a layer boundary and the caller's
  best move is `tracing::error!(error = ?err)` to dump the chain.

## Alternatives considered

### Option A: Keep the status quo

- **Pros**: No churn.
- **Cons**: No documented rule means the next variant added will be a
  coin flip. `Internal(String)` will grow more call sites.
- **Why rejected**: The whole point of writing an ADR for this is to
  freeze a convention before the enum grows further.

### Option B: All variants are source-bearing

- **Pros**: Maximum uniformity.
- **Cons**: A `BudgetExceeded` source-bearing variant would box a
  `BudgetViolation` and force every caller to `downcast_ref::<...>()`
  to read the axis. The information is right there in the type system;
  hiding it behind `dyn Error` is worse ergonomics.
- **Why rejected**: Loses the very structure that motivated typed
  variants in PR #60.

### Option C: All variants are typed (custom enums everywhere)

- **Pros**: The richest API for callers — every failure has named
  cases to switch on.
- **Cons**: Forces every subsystem to define and maintain its own
  error enum even when the failure has no useful structure (a HTTP
  timeout, a TCP reset). Lots of boilerplate; no real callers will
  branch on the cases.
- **Why rejected**: Over-engineered. The source-bearing shape exists
  precisely because most foreign errors are not worth re-enumerating.

### Option D: Drop `OrchestratorError` and surface per-subsystem types

- **Pros**: No central enum to constrain.
- **Cons**: Every cross-subsystem function would have to choose which
  per-subsystem error to return, or define its own. The workspace
  loses the `Result<T>` alias and the single point of `?` propagation.
- **Why rejected**: ADR-0001 already commits to a workspace error
  type. Splitting now would invalidate that decision without a real
  benefit.

### Option E: A four-shape rule that splits source-bearing into
"transparent" and "categorized"

- **Pros**: Lets some source-bearing variants carry a category label
  in their `#[error(...)]` string (current state) and others use
  `#[error(transparent)]` to forward to the source directly.
- **Cons**: The choice between the two is purely cosmetic. Adding a
  fourth shape to the rule is over-specification.
- **Why rejected**: The two are interchangeable today; both are
  source-bearing for the rule's purpose. If a future need arises to
  distinguish them, this ADR can be superseded.

## Consequences

### Positive

- New contributors have a single, written rule: pick the shape that
  matches the payload semantics.
- `Internal(String)` is gone, so the path of least resistance for the
  next failure is to model it properly.
- `PlanError` is now pattern-matchable at the top level:

  ```rust
  match err {
      OrchestratorError::PlanInvalid(PlanError::Cycle { involved }) => { ... }
      OrchestratorError::PlanInvalid(_) => { ... }
      OrchestratorError::BudgetExceeded(BudgetViolation::DeadlineExceeded { .. }) => { ... }
      _ => { ... }
  }
  ```

### Negative / trade-offs

- A genuine future "I do not have a better category and the cause is
  important" case has to either reach for the closest source-bearing
  variant or motivate a new one. Acceptable: the friction is the
  point.
- The convention has to be enforced by code review; no clippy lint
  catches a malformed addition.

### Follow-up actions

- `OrchestratorError`'s rustdoc and the `crates/core/README.md`
  "Notable design choices" section now reference this ADR.
- If a future variant cannot be classified under the three shapes,
  the right move is to supersede this ADR rather than to bend it.

## References

- Implementation PR — `refactor(core): formalize OrchestratorError shape and drop Internal`.
- Related: [ADR-0002](0002-multi-provider-llm-abstraction.md) (Provider trait), the original consumer of source-bearing variants.
- Related: PR #59 (source-chain) and PR #60 (`BudgetExceeded` typed),
  whose decisions this ADR formalizes.
