# ADR-0009: Validation gate criteria for entering Phase 2

- **Status**: Accepted
- **Date**: 2026-05-26
- **Deciders**: @isnow-git

## Context and problem statement

Phase 1 closed with a working linear pipeline (classifier → planner →
router → executor → cost ledger) demonstrable via the
`02_summarize_mock` example. Phase 2 ("Real RAG") will graft a real
retrieval subsystem on top of that pipeline. Without an explicit
*validation gate* between the two phases, Phase 2 risks being started
on faith — adding hybrid search and reranking to a pipeline whose
classifier accuracy and orchestration overhead nobody has measured.

The cost of a missing gate is paid late: every Phase 2 PR either has
to re-derive the Phase 1 baseline (waste) or trusts that "it
probably works" (regression risk).

Phase 1.5 is the validation phase. This ADR locks the criteria for
declaring the foundation "validated" and the gate cleared.

## Decision

Phase 2 is allowed to start only when every criterion below is met
on the project's reference benchmark corpus. The criteria split into
**quantitative** (must measure cleanly) and **qualitative** (must
hold by inspection / property tests).

### Quantitative criteria

| Metric | Threshold | Rationale |
|---|---|---|
| Classifier accuracy on the bench corpus | ≥ 80 % | Below this, Tier 1 routing loses to a "just call the cloud" baseline on most prompts. 80 % is a conservative floor; the embedding classifier (issue #78) should land well above. |
| Orchestration overhead (p50, MockProvider) | ≤ 5 ms / request | The overhead the orchestrator adds on top of a zero-latency provider. Above 5 ms the cost-aware story breaks down on short calls. |
| Orchestration overhead (p95, MockProvider) | ≤ 25 ms / request | Tail latency budget. Above 25 ms suggests a lock or allocation hot path. |
| Cost-ledger arithmetic error | ≤ 0 micros | Cost accumulation is integer (per ADR-0006 / PR #56). The expected error is exactly zero; any drift indicates a regression in the math or in the pricing lookup. |
| Deterministic re-run | byte-for-byte identical bench output across 3 consecutive runs with MockProvider | Anything that prevents determinism (clock-based IDs, HashMap ordering, async race) is a bug. |

The bench corpus itself ships in the repo (issue #76); the thresholds
above apply *to that specific corpus at the version pinned by the
PR landing this ADR's implementation*.

### Qualitative criteria

- **Per-step ledger is observable.** Every prompt produces a
  `Vec<StepEvent>` reflecting actual execution, no missing entries,
  no zero-latency where work was done.
- **No panics on the corpus.** `unwrap`/`expect`/`unreachable!` may
  exist (per workspace lints) only on code paths the corpus does not
  hit. Running the bench end-to-end must never panic.
- **`Plan::validate` always passes on emitted plans.** The planner
  contract that landed in PR #61 holds; the bench failing this is a
  planner regression.
- **Typed errors propagate.** When a step fails, the bench logs an
  `OrchestratorError` variant that is one of `Provider`, `Cache`,
  `Planner`, `Executor`, `BudgetExceeded`, `PlanInvalid`, or
  `Config` — never a free-form string masquerading as a typed
  variant.
- **ADR-0008's Tier 1 default holds.** Every prompt that the
  classifier routes to a known intent goes through orchestrator-side
  templates, not an agentic loop. The bench output records the
  classifier decision so a manual audit can verify the routing
  matches the rule.

## Rationale

- **Numeric thresholds force honesty.** "Good enough" without a
  number means whatever the contributor wants it to mean on the day
  of the PR. Pinning 80 % accuracy, 5 ms / 25 ms latency, zero cost
  drift removes the wiggle room.
- **The bench corpus is the contract.** Tying the thresholds to a
  named corpus means the gate is reproducible — anyone can rerun
  the bench and check. The corpus is small enough (≥ 10 prompts) to
  be auditable, large enough to exercise the classifier on both
  known intents and fallback.
- **Determinism is the precondition for everything else.** A
  non-deterministic pipeline cannot be optimized, debugged, or
  regression-tested. Insisting on byte-for-byte identical runs
  surfaces hidden non-determinism (HashMap iteration order, time-
  based IDs, async scheduling) before it bites under load.
- **The qualitative criteria are about types, not vibes.** "Typed
  errors propagate", "Plan::validate holds", "ADR-0008 Tier 1
  default" — each is a property the type system + tests can check;
  none is "looks good to me".
- **The gate is forward-looking, not punitive.** The current Phase 1
  artifacts (keyword classifier, mock-based example) almost
  certainly do not meet the 80 % threshold yet — that is the whole
  reason Phase 1.5 exists. Failing the gate is the *expected* state
  until the embedding classifier lands.

## Alternatives considered

### Option A: Gate by code coverage only

- **Pros**: Easy to automate, well-tooled (`cargo-llvm-cov`).
- **Cons**: Coverage tells you which lines ran, not whether the
  pipeline produces correct, fast, cost-attributable results.
  Coverage at 95 % with a broken classifier is still broken.
- **Why rejected**: Coverage is a proxy for "did the test exercise
  the code". The gate has to measure end-to-end behavior.

### Option B: Gate by manual code review only

- **Pros**: Zero tooling cost. Senior judgment can catch what
  metrics miss.
- **Cons**: Solo project; the reviewer and the author are the same
  person. Manual review re-runs are not reproducible months later.
- **Why rejected**: Solo dev needs a checklist, not a conscience.

### Option C: Gate by external evaluation service (Vellum, Braintrust, Phoenix)

- **Pros**: Industry-standard tooling, richer metrics (toxicity,
  groundedness, etc.).
- **Cons**: External dependency, paid tiers, vendor lock-in,
  out-of-repo configuration. Most metrics those services offer
  (toxicity, factuality) are not what OpenOrchestra is being
  measured on — orchestration overhead, classifier accuracy, cost
  drift live in-repo or nowhere.
- **Why rejected**: Wrong toolset for the metrics that matter to
  the project. May revisit when Phase 4 evaluation needs land.

### Option D: No gate, start Phase 2 immediately

- **Pros**: No bookkeeping, ships faster.
- **Cons**: Phase 2 will rediscover Phase 1 bugs as RAG failures,
  with extra retrieval-shaped surface to confuse the diagnosis.
- **Why rejected**: The whole point of phases is to know what
  works before adding what does not.

### Option E: Gate with statistical confidence intervals

- **Pros**: Methodologically rigorous; expresses uncertainty
  honestly.
- **Cons**: Tiny bench corpus (~10 prompts) cannot support
  meaningful confidence intervals. The thresholds above are pinned
  to the corpus *as a fixture*, not to a population estimate.
- **Why rejected**: Premature rigor for the bench size in scope.
  When the corpus grows past hundreds of prompts, this ADR can be
  superseded with a statistical version.

## Consequences

### Positive

- Phase 2 starts only when the foundation is measurably solid.
- Future regressions on Phase 1 behavior are caught by re-running
  the bench; the gate doubles as a CI check after the harness
  lands.
- The thresholds give a clear acceptance bar for the embedding
  classifier (issue #78): "match or beat 80 %".
- The corpus + thresholds form a public artifact that demonstrates
  the cost-aware claim without requiring readers to re-derive it.

### Negative / trade-offs

- The thresholds are pinned to a specific corpus version. Corpus
  edits invalidate prior measurements; a CI artifact pinning the
  corpus hash to the gate run helps but does not eliminate the
  bookkeeping cost.
- Failing the gate blocks Phase 2 work entirely. If the classifier
  cannot reach 80 % on the corpus for legitimate reasons (corpus
  too hard, intent space too narrow), the threshold has to be
  revised by superseding this ADR rather than by lowering the bar
  silently.
- The qualitative criteria require manual audit per release. A
  future automation pass (lint that scans for `unwrap` outside
  test, CI-grep for typed errors) is desirable but out of scope
  for this ADR.

### Follow-up actions

- The bench harness (issue #76) implements the measurement of
  every quantitative criterion above.
- The embedding classifier (issue #78) is the work that the gate
  is designed to validate.
- A CI job that runs the bench against the corpus and fails on
  threshold violations is a Phase 1.5 chore; track separately if
  it grows beyond a one-liner.

## References

- [ADR-0006](0006-decouple-cost-from-provider-response.md) — pricing
  decoupled from providers; the cost-arithmetic-error criterion
  builds on its integer-cost guarantees.
- [ADR-0007](0007-orchestrator-error-shape.md) — the typed-error
  qualitative criterion relies on its three-shape rule.
- [ADR-0008](0008-two-tier-tool-invocation.md) — the Tier 1 default
  criterion follows from its two-tier strategy.
- Related issues: [#76](https://github.com/isnow-git/openorchestra/issues/76) (bench harness),
  [#78](https://github.com/isnow-git/openorchestra/issues/78) (embedding classifier),
  [ADR-0010](0010-embedding-intent-classifier.md) (classifier design — written next).
