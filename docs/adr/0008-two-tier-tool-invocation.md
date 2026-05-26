# ADR-0008: Two-tier tool invocation (orchestrator-side rules + agentic fallback)

- **Status**: Accepted
- **Date**: 2026-05-26
- **Deciders**: @isnow-git

## Context and problem statement

"Tools" in an LLM system can mean two very different things, and the
codebase has so far been ambiguous about which it serves:

- **Orchestrator-side tool invocation** — the orchestrator classifies
  the prompt, decides which deterministic functions to call (date
  math, structured lookups, format conversions, entity extraction),
  invokes them locally, and stuffs the results into the LLM prompt.
  *One* LLM call, fully enriched. Token cost is bounded by the size
  of the final prompt; tool execution is essentially free.

- **LLM-native agentic tool calling** — the orchestrator declares tool
  schemas (JSON) to the LLM, the LLM emits structured `tool_call(name,
  args)`, the orchestrator runs the tool, feeds the result back, the
  LLM decides what to do next. Repeat until the model declares it is
  done. *N* LLM calls per query, each carrying the prior tool I/O in
  context.

These produce very different cost curves. For a query like *"quel
jour est-on dans 47 jours"*:

- Orchestrator-side: rule classifier matches → invokes `add_days`
  locally → injects "Date: 15 jan 2026. +47j: 3 mars 2026" into the
  prompt → one LLM call with ~100 tokens.
- Agentic: 3-5 LLM round-trips (call `get_today`, receive date, call
  `add_days`, receive result, summarize). ~500-2000 tokens. Variable
  latency.

OpenOrchestra's stated value is "cost-aware by design". The choice of
tool-invocation default has to reflect that.

The current code carries a `SupportsToolCalling` marker on `Provider`
without specifying which of the two meanings it has. Future code that
reads "supports tool calling" cannot tell whether to expect a one-shot
enrichment loop or a multi-turn agentic loop.

## Decision

OpenOrchestra adopts a **two-tier tool invocation strategy**:

- **Tier 1 (default): orchestrator-side rules.** A future `Tool` trait
  plus a `ToolRegistry` (introduced in a later issue) collects
  deterministic functions. The planner classifies the incoming
  prompt, decides which tools fit, and invokes them before any LLM
  call. The LLM sees a single enriched prompt.

- **Tier 2 (fallback, Phase 4): LLM-native agentic loops.** When the
  Tier 1 classifier cannot route confidently, or when the workload
  genuinely needs multi-step LLM reasoning, the executor escalates
  to agentic tool calling. Providers advertise this capability via
  the marker trait **`SupportsAgenticToolCalling`** (renamed from
  the previous `SupportsToolCalling` for clarity).

- **Escalation criterion** is data-driven and lives in the router:
  - Classifier confidence below a configured threshold → escalate.
  - User-supplied query hint (e.g. "open-ended", "research") that
    explicitly opts in to agentic.
  - Explicit fallback when Tier 1 returns a degenerate plan.

This ADR specifies the strategy; the concrete `Tool` trait, the
`ToolRegistry`, and the classifier implementation land in follow-up
issues. The only code change in the ADR's accompanying PR is the
marker-trait rename and rustdoc clarification.

## Rationale

- **Cost is the project's defining constraint.** A factor 5-20× token
  difference on common workloads is not a micro-optimization — it is
  the entire pitch of the project. Picking Tier 1 as default is
  consistent with that.
- **Tier 1 is deterministic.** Tool outputs are tested, cacheable,
  not subject to hallucination. Observability is easy.
- **Tier 2 stays available for cases Tier 1 cannot serve.**
  Multi-hop reasoning, open-ended exploration, and queries whose
  intent the classifier cannot map are exactly the cases agentic
  excels at. Removing it would close off real use cases.
- **The split is honest.** Tier 1 is not a novel design — it is the
  classical NLU pipeline pattern (intent classification → slot
  filling → enrichment → generation) that pre-dated LLM agentic
  frameworks by a decade. Modern frameworks (LangChain ReAct, AutoGen)
  moved deliberately away from this pattern because it scales worse
  to open-ended queries; for OpenOrchestra's cost-sensitive,
  measurable thesis, going back is the right move *for the default*,
  not because Tier 1 is new or better at everything.
- **The rename pays off at every use site.**
  `SupportsAgenticToolCalling` makes the meaning unambiguous in code
  reviews: a provider that flips that bit is committing to agentic
  loops, not to orchestrator-side enrichment.

## Alternatives considered

### Option A: Agentic only (LangChain ReAct-style)

- **Pros**: Single, uniform mechanism. The LLM handles all dispatch;
  the orchestrator does not need a classifier.
- **Cons**: 5-20× more tokens than necessary for queries with
  deterministic enrichment paths. Latency suffers proportionally.
  Cost ledger gets dominated by re-prompting overhead.
- **Why rejected**: Direct contradiction with the project's
  cost-aware thesis. Agentic remains valuable as a fallback (Tier 2),
  not as the default.

### Option B: Orchestrator-side only (no agentic fallback)

- **Pros**: Cheapest possible architecture. Every query path is
  deterministic and measurable. No LLM-driven dispatch to debug.
- **Cons**: Open-ended queries ("plan a 3-step trip", "compare these
  products on whichever axes matter most") are essentially
  unserveable. The classifier becomes the bottleneck — every new
  intent requires a new rule, and rule interactions explode
  combinatorially.
- **Why rejected**: Loses too much expressiveness. The project should
  serve real workloads, not just the easy half.

### Option C: Both tiers run in parallel, take the better answer

- **Pros**: Maximum quality — never wrong because the cheap path
  missed a nuance.
- **Cons**: Doubles the latency floor (Tier 2 is slow) and the cost
  floor (Tier 2 is expensive). Defeats the cost argument *every
  single query*, even those Tier 1 served perfectly.
- **Why rejected**: Wastes the savings Tier 1 was supposed to deliver.

### Option D: Two-tier with explicit escalation (selected)

- **Pros**: Cheap default; fallback exists for hard cases; the
  escalation criterion is configurable per deployment.
- **Cons**: Two modes to test and observe. The classifier confidence
  signal needs calibration before the escalation threshold is
  meaningful.
- **Why selected**: Best balance of cost and coverage. The classifier
  calibration work is real but bounded; the alternative (paying
  agentic cost on every query) is worse.

### Option E: Defer the decision, ship only LLM-native marker

- **Pros**: No ADR debt, no rename.
- **Cons**: Every PR that touches tools risks introducing assumptions
  that conflict with the eventual two-tier design. The longer the
  ambiguity persists, the more rewrite-on-discovery there is.
- **Why rejected**: The cost of writing this ADR is hours; the cost
  of unwinding hidden assumptions later is days.

## Consequences

### Positive

- A clear, documented default ("Tier 1 unless escalated").
  Contributors no longer have to guess whether the project is
  agentic-first or rule-first.
- `SupportsAgenticToolCalling` reads correctly at every call site.
  Future providers (Anthropic, OpenAI) flip that bit consciously.
- The future `Tool` / `ToolRegistry` work has a clear shape to
  conform to, before the code lands.
- Open-ended queries still have a path forward via Tier 2 — the
  design does not foreclose them.

### Negative / trade-offs

- A real classifier has to exist before Tier 1 can do anything
  useful. Phase 1 ships none; the planner crate is currently a stub.
- Escalation thresholds must be tuned per deployment. There is no
  one-size value that works for all workloads.
- Tier 2 (agentic) needs a serious implementation eventually —
  multi-turn state, tool I/O routing, error handling. That is Phase 4
  work; the marker trait is just a promise.
- This ADR codifies a known pattern as "the project's default".
  Reviewers reading the project should not mistake this for novelty.

### Follow-up actions

- Rename `SupportsToolCalling` to `SupportsAgenticToolCalling` in the
  same PR that introduces this ADR (one trait + the Ollama impl + a
  test). Update rustdoc to reference this ADR.
- Update `crates/core/README.md` § "Notable design choices" to point
  at this ADR.
- Update `docs/architecture/overview.md` so the "Tools" stage in the
  request lifecycle diagram is unambiguously the Tier 1 path.
- Open a follow-up issue for the `Tool` trait + `ToolRegistry`
  skeleton (Phase 1 / 2 hinge work — likely paired with the planner
  classifier).

## References

- [ADR-0002](0002-multi-provider-llm-abstraction.md) — Provider trait
  and capability markers, of which `SupportsAgenticToolCalling` is
  one.
- [ADR-0007](0007-orchestrator-error-shape.md) — error shape for
  failures escalating from Tier 1 to Tier 2 will follow the
  source-bearing / typed split documented there.
- LangChain ReAct discussion — typical agentic reference. The
  contrast with Tier 1 is the genesis of this ADR.
