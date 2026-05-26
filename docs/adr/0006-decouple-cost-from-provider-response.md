# ADR-0006: Decouple cost computation from Provider response

- **Status**: Accepted
- **Date**: 2026-05-26
- **Deciders**: @isnow-git

## Context and problem statement

Every LLM call yields a token usage report and a monetary cost. The
original `CompletionResponse` carried both: `usage: TokenUsage` *and*
`cost: Cost`, forcing each `Provider` implementation to know its own
per-token rates and to compute the cost in-line with completion.

Three pressures argue against that coupling:

- **Pricing drifts month to month.** Cloud providers publish new rate
  cards on their own schedule, change pricing per model, and sometimes
  expose the same model at different prices through different gateways.
  A rate table inside the provider crate must be edited every time
  upstream changes — maintenance work that has nothing to do with the
  provider integration itself.
- **Multiple pricing strategies are legitimate.** Negotiated rates, free
  tiers, hosted inference resellers, and locally-hosted models all need
  to compute cost differently. Hardcoding one rate table per provider
  forecloses any of these without a code change.
- **Provider tests should not have to know about pricing.** Asserting
  that an Ollama call produced `Cost::ZERO` is testing the provider; it
  should not also be testing the pricing table.

## Decision

`CompletionResponse` reports only `(content, usage, model)`. Cost
computation is a separate concern owned by a new trait:

```rust
pub trait Pricing: Send + Sync {
    fn cost(&self, provider: &str, model: &str, usage: TokenUsage) -> Cost;
}
```

A default in-memory implementation `StaticPricing` ships in
`openorchestra-core`. It is backed by a `HashMap<(provider, model), ModelRate>`
where `ModelRate` stores rates as integer **micros per million tokens**
(matching the `$X per 1M tokens` format every cloud provider uses).
Unknown `(provider, model)` pairs return [`Cost::ZERO`] by convention; a
`StaticPricing::rate()` accessor lets callers that need it distinguish
"free" from "unknown".

The executor (when it lands) will own a `Pricing` instance and consult
it after each provider call to derive the cost for accounting and budget
enforcement.

## Rationale

- **Provider implementations stay focused.** Each backend's job is to
  speak the wire format, return tokens, and identify the model. Nothing
  about that responsibility requires knowledge of pricing.
- **Pricing updates are config changes, not code changes.** Updating a
  rate becomes a one-line edit to a `StaticPricing` builder call, or a
  swap to a different `Pricing` implementation entirely — no provider
  crate is recompiled.
- **Local providers cost nothing by construction.** An Ollama call
  through an empty `StaticPricing` returns `Cost::ZERO` because no
  rate is registered. There is no special case in the provider.
- **Multiple pricing implementations can coexist.** Tests use a small
  hardcoded `StaticPricing`. A production binary might build a
  `StaticPricing` at startup from a YAML rate card, or implement a
  custom `Pricing` that hits a rate-card service. Provider code does not
  notice.
- **Integer arithmetic.** `ModelRate` stores rates as `u64` micros per
  million tokens; cost is computed as `tokens * rate / 1_000_000`.
  Combined with the integer-micro-cent representation in
  [`Cost`](../../crates/core/src/cost.rs) (ADR-implicit, landed in
  PR #56), accumulation is exact across arbitrary numbers of calls.

## Alternatives considered

### Option A: Cost lives on `CompletionResponse` (previous design)

- **Pros**: One round-trip from provider to cost. Caller never has to
  remember to look up pricing.
- **Cons**: Couples provider implementations to upstream pricing drift
  (see §Context). Forces a rate table to live in every provider crate.
- **Why rejected**: The very thing the project's "cost-aware by design"
  thesis demands is *explicit, replaceable* cost — not cost baked into
  whichever provider happens to handle the request.

### Option B: Cost computed by a `Wrap<P: Provider>` decorator

- **Pros**: The provider stays clean; the decorator implements
  `Provider` and adds pricing on top.
- **Cons**: A `Wrap<P>` decorator hides what is in fact a separate
  concern behind the `Provider` trait. Discoverability suffers; the
  composition becomes implicit.
- **Why rejected**: The seam should be visible in the type system, not
  buried in a wrapper.

### Option C: `Provider::pricing(&self) -> &dyn Pricing`

- **Pros**: Pricing reachable from any provider handle, no separate
  lookup.
- **Cons**: Same coupling problem as Option A. The provider still has
  to ship the pricing — the trait method just hides who owns the table.
- **Why rejected**: Moves the problem rather than solving it.

### Option D: Executor computes cost in line, no `Pricing` trait

- **Pros**: One fewer trait to learn.
- **Cons**: The executor crate becomes the home of every per-model rate
  in the workspace. Unit-testing the executor against varied pricing
  schemes requires either inline cost tables or yet another seam.
  Eventually the seam is re-extracted under a less natural name.
- **Why rejected**: The seam will be needed; introducing it now costs
  one new trait, deferring it makes everything that depends on cost
  computation harder to substitute in tests.

## Consequences

### Positive

- Provider implementations are testable without thinking about pricing
  at all.
- Pricing tables can be loaded from disk, fetched from a rate-card
  service, or hardcoded — the provider does not care.
- Local providers (Ollama, future on-device models) report `Cost::ZERO`
  by simply not being registered in the pricing table, with no
  per-provider branching.
- The `Pricing` trait is object-safe (`Box<dyn Pricing>` works), so the
  executor can swap pricing strategies at runtime without generic
  parameters cascading through.

### Negative / trade-offs

- Two-step lookup at the call site: the provider returns
  `(usage, model)`, then the caller invokes `pricing.cost(...)` to turn
  that into a `Cost`. The previous one-step path is gone.
- Unknown `(provider, model)` pairs silently yield `Cost::ZERO`. This is
  documented; a stricter `try_cost(...) -> Option<Cost>` could be added
  later if the silent-free behavior proves a footgun, but the current
  default is friendly to the "Ollama is free" common case.
- `HashMap<(String, String), ModelRate>` lookups allocate two `String`s
  per call. Acceptable today; if the cost ledger becomes hot, a custom
  key type with `Borrow<(&str, &str)>` lookups would close the gap
  without changing the trait.

### Follow-up actions

- The executor (open issue) will own a `Pricing` instance and call it
  after every provider response.
- Documentation in `docs/architecture/overview.md` should be updated to
  reflect the new seam once the executor lands (deferred so the docs do
  not get ahead of the code).
- If a `Capabilities`-style runtime descriptor is ever introduced
  (see ADR-0002 §Negative), it must not start ferrying pricing too —
  the split established here is intentional and should be preserved.

## References

- Implementation PR — `refactor(core): decouple cost computation from Provider response`.
- Related: [ADR-0002](0002-multi-provider-llm-abstraction.md) (Provider
  trait and capability traits).
- Related: integer-micro-cent representation in
  [`crates/core/src/cost.rs`](../../crates/core/src/cost.rs).
