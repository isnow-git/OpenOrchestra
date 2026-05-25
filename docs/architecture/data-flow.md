# Data flow

> **Status**: placeholder. This document will be filled in during Phase 2,
> once retrieval and memory are real subsystems and the data-flow story
> becomes non-trivial.

For now, the high-level flow is described in
[overview.md § Request lifecycle](overview.md#request-lifecycle).

Topics this document will cover when written:

- How user prompts are normalized and tokenized.
- The shape of context bundles passed between retrieval and the LLM.
- How memory (conversational state) is threaded across requests.
- The contract between the executor and the observability ledger.
- How tool outputs are folded back into prompts.
