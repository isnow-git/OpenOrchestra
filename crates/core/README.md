# openorchestra-core

Shared types, traits, and error definitions for the [OpenOrchestra](https://github.com/isnow-git/openorchestra) workspace.

This crate is the foundation of the workspace. It defines:

- The **core domain types**: `RequestId`, `TokenUsage`, `Cost`, `Latency`, `Budget`.
- The **provider-agnostic traits** that the rest of the workspace implements: `Provider`, `Retriever`, `Cache`, `Planner`, `Executor`.
- The **error type hierarchy** rooted at `OrchestratorError`.
- A convenient `Result<T>` alias.

`openorchestra-core` has **no dependency on any other crate in the workspace**. Every other crate depends on it. This makes it the natural place for abstractions and the natural choice when you want to write a custom implementation of any subsystem.

## Status

Work-in-progress. APIs are not yet stable. See the [project roadmap](https://github.com/isnow-git/openorchestra/blob/main/docs/roadmap.md).

## License

MIT — see [LICENSE](../../LICENSE).
