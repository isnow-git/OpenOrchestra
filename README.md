<div align="center">

# OpenOrchestra

**A modular, cost-optimized LLM orchestration engine, written in Rust.**

Route prompts intelligently between local models (Ollama) and cloud providers (Anthropic, OpenAI, and more) to balance cost, latency, and quality — with semantic caching, hybrid RAG, and full token accounting, all built from first principles.

[![CI](https://github.com/isnow-git/openorchestra/actions/workflows/ci.yml/badge.svg)](https://github.com/isnow-git/openorchestra/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.94+-orange.svg)](https://www.rust-lang.org)
[![Status](https://img.shields.io/badge/status-phase%201%20%E2%80%94%20WIP-yellow.svg)](#project-status)
[![Architecture](https://img.shields.io/badge/architecture-library--first-success.svg)](docs/architecture/overview.md)

[Architecture](docs/architecture/overview.md) ·
[Roadmap](docs/roadmap.md) ·
[Examples](examples/) ·
[ADRs](docs/adr/)

</div>

---

## Why OpenOrchestra?

Most LLM applications today are built on top of opaque frameworks that abstract away the parts that matter most: **token economics, provider routing, retrieval quality, and prompt structure**. The result is systems that work in demos but cost ten times more than they should in production, send every request to the same expensive cloud model regardless of complexity, and whose behavior is impossible to debug.

OpenOrchestra is built on the opposite principle: **every component is explicit, measurable, and replaceable**. It is not a framework that hides complexity — it is a set of composable Rust crates that expose it, so you can understand and optimize every byte of context, every API call, and every cache hit.

A core design choice: OpenOrchestra is **local-first**. Ollama is the default provider, which means the entire pipeline runs on your machine with zero per-request cost. Cloud providers (Anthropic, OpenAI) are first-class but optional — the router decides which model to use based on the task at hand, not the framework.

The goal is not to be the easiest LLM library. The goal is to be the one you reach for when you need to **understand what your system is doing**, and **why it costs what it costs**.

---

## Highlights

- **Library-first architecture** — Each subsystem (planner, retrieval, LLM router, cache, executor) is an independent crate you can use, replace, or ignore.
- **Local-first, multi-provider** — Ollama by default. Anthropic, OpenAI, and other providers are pluggable through a unified `Provider` trait.
- **Cost-aware by design** — Every operation tracks tokens, latency, and currency cost. Budgets are enforced at execution time, not after.
- **Intelligent routing** — Cheap local models classify and filter; expensive cloud models reason when warranted. Routing decisions are explicit and tunable.
- **Hybrid retrieval** — BM25 + dense embeddings + reranking, with semantic chunking and context compression.
- **Two-tier caching** — Exact-match cache plus semantic similarity cache, with explicit invalidation contracts.
- **DAG-based execution** — Plans are directed acyclic graphs, enabling parallelism, partial results, and clean error boundaries.
- **Built in Rust** — No GIL, no garbage collector surprises, strong typing across module boundaries.

---

## Quick start

> **Status:** Phase 1 is under active development. APIs are not stable yet. See [Project status](#project-status) below.

### Prerequisites

- Rust 1.94 or newer ([install](https://www.rust-lang.org/tools/install))
- Docker & Docker Compose (for Redis, Qdrant, Postgres)
- One of the following:
  - **[Ollama](https://ollama.com)** installed locally (recommended, fully offline) — `ollama pull llama3.1:8b`
  - **An API key** for a cloud provider (Anthropic, OpenAI) — see [docs/providers.md](docs/providers.md)

### Run the example

```bash
# 1. Clone
git clone https://github.com/isnow-git/openorchestra.git
cd openorchestra

# 2. Start the supporting services (Redis + Qdrant)
docker compose up -d

# 3. Configure your providers (at least one)
cp .env.example .env
# edit .env — set OLLAMA_HOST and/or ANTHROPIC_API_KEY, OPENAI_API_KEY

# 4. Run the minimal pipeline example
cargo run --example 01_summarize_minimal
```

You should see a summarization pipeline execute end-to-end, with per-step token usage, latency, and (where applicable) cost printed to stdout.

To explore more capabilities:

```bash
cargo run --example 02_rag_qa              # retrieval-augmented Q&A
cargo run --example 03_multi_provider      # route between Ollama and cloud providers
cargo run --example 04_custom_pipeline     # build your own DAG
cargo run --example 05_actix_server        # expose the pipeline over HTTP
```

---

## Local development

OpenOrchestra ships a `docker-compose.yml` that provisions the two infrastructure services the library needs during development: **Redis** (for caching) and **Qdrant** (for vector retrieval).

LLM providers (Ollama, Anthropic, OpenAI) are intentionally **not** part of the Compose stack — OpenOrchestra is provider-agnostic by design, and Ollama in particular runs better natively (direct GPU access, lower latency).

### Starting the services

```bash
docker compose up -d
```

The first run pulls the images (~150 MB total). Subsequent starts are instant.

### Checking that everything is healthy

```bash
docker compose ps
```

Both services should report `(healthy)` within a few seconds:

```
NAME                      IMAGE                    STATUS              PORTS
openorchestra-redis       redis:8-alpine           Up 5s (healthy)     127.0.0.1:6379->6379/tcp
openorchestra-qdrant      qdrant/qdrant:v1.17      Up 5s (healthy)     127.0.0.1:6333-6334->6333-6334/tcp
```

You can also hit the services directly to confirm connectivity:

```bash
# Redis — should return PONG
docker compose exec redis redis-cli ping

# Qdrant — should return a JSON status payload
curl http://localhost:6333/readyz
```

The Qdrant Web UI is available at <http://localhost:6333/dashboard> for visual inspection of collections and points.

### Stopping the services

```bash
docker compose down        # stops containers, KEEPS volumes (data preserved)
docker compose down -v     # stops containers AND wipes volumes (clean slate)
```

### Port conflicts

If you already run Redis or Qdrant locally on the default ports (6379, 6333, 6334), create a `docker-compose.override.yml` next to the main file to remap them. That file is gitignored and stays local to your machine.

### Performance note for Windows / macOS users

Data is persisted in **named Docker volumes** rather than bind mounts. On Windows (WSL2) and macOS this is significantly faster — bind mounts cross the host ⇄ VM filesystem boundary and add noticeable I/O latency, which would hurt Qdrant's vector operations and Redis's AOF fsyncs.

---

## Architecture overview

OpenOrchestra is organized as a Cargo workspace of independent crates, each with a single responsibility:

```mermaid
flowchart TD
    Input([User prompt]) --> Classifier[Intent classifier]
    Classifier --> Planner[Planner]
    Planner --> Retrieval[Retrieval]
    Planner --> Memory[Memory]
    Planner --> Tools[Tools]
    Retrieval --> Router[LLM Router]
    Memory --> Router
    Tools --> Router
    Router --> CacheCheck{Cache hit?}
    CacheCheck -->|yes| Output([Response])
    CacheCheck -->|no| Executor[Executor]
    Executor --> Providers{Provider router}
    Providers -->|local| Ollama[Ollama]
    Providers -->|cloud| Anthropic[Anthropic / OpenAI]
    Ollama --> Observability[Observability]
    Anthropic --> Observability
    Observability --> Output

    classDef entry fill:#E1F5EE,stroke:#0F6E56,color:#04342C
    classDef logic fill:#EEEDFE,stroke:#534AB7,color:#26215C
    classDef io fill:#E6F1FB,stroke:#185FA5,color:#042C53
    classDef provider fill:#FAEEDA,stroke:#854F0B,color:#412402
    class Input,Output entry
    class Classifier,Planner,Router,Executor,CacheCheck,Providers logic
    class Retrieval,Memory,Tools,Observability io
    class Ollama,Anthropic provider
```

For a detailed walkthrough, see [docs/architecture/overview.md](docs/architecture/overview.md).

### Crates

| Crate | Role |
|---|---|
| [`core`](crates/core) | Shared types, traits, errors. No HTTP, no I/O assumptions. |
| [`planner`](crates/planner) | Intent classification and DAG plan generation. |
| [`retrieval`](crates/retrieval) | Hybrid search, chunking, reranking, context compression. |
| [`llm`](crates/llm) | Provider abstraction (Ollama, Anthropic, OpenAI), routing, prompt compilation, token accounting. |
| [`cache`](crates/cache) | Exact-match and semantic-similarity caching. |
| [`executor`](crates/executor) | DAG execution with parallelism, retries, and budget enforcement. |
| [`observability`](crates/observability) | Structured tracing, cost ledger, evaluation hooks. |

---

## Roadmap

OpenOrchestra is developed in four explicit phases. Each phase has a clear deliverable and a corresponding milestone.

| Phase | Focus | Deliverables |
|---|---|---|
| **Phase 1 — Foundations** | Minimal working pipeline | Single-model summarization with SQLite vector store. End-to-end token and cost logging. |
| **Phase 2 — Real RAG** | Retrieval quality | Hybrid search, reranking, semantic chunking, query rewriting, short-term memory. |
| **Phase 3 — Cost optimization** | Budget discipline | Semantic cache, prompt caching, LLM router with cascading, context compression. |
| **Phase 4 — Scale & agents** | Production-grade | Dynamic plans, self-correction, distributed workers, continuous evaluation, optional `apps/reference-server` binary. |

See [docs/roadmap.md](docs/roadmap.md) for the detailed breakdown, including what is intentionally **out of scope** for each phase.

---

## Use as a library

OpenOrchestra is designed to be embedded in your own Rust application. The minimal building block is a `Pipeline`, composed of crates you choose:

```rust
use openorchestra_core::{Pipeline, RoutingStrategy};
use openorchestra_planner::TemplatePlanner;
use openorchestra_llm::{Router, providers::{Ollama, Anthropic}};
use openorchestra_executor::Executor;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Register both local and cloud providers
    let ollama = Ollama::new("http://localhost:11434", "llama3.1:8b")?;
    let anthropic = Anthropic::from_env()?;

    // Route by task: simple classification stays local, complex reasoning goes cloud
    let router = Router::builder()
        .add_provider(ollama)
        .add_provider(anthropic)
        .strategy(RoutingStrategy::CostThenQuality { max_cost_usd: 0.05 })
        .build();

    let pipeline = Pipeline::builder()
        .planner(TemplatePlanner::default())
        .router(router)
        .executor(Executor::new())
        .build();

    let result = pipeline.run("Summarize the attached document.").await?;
    println!("{}", result.output);
    println!("Cost: {:.4} USD | Latency: {}ms", result.cost_usd, result.latency_ms);

    Ok(())
}
```

For more complete examples — including custom retrieval, custom routers, and HTTP exposition — see the [`examples/`](examples/) directory.

---

## Project status

OpenOrchestra is a **work-in-progress portfolio and learning project**. It is built in public to demonstrate engineering practices around LLM systems, not to compete with established frameworks.

**Current phase:** Phase 1 — Foundations. See the [GitHub Project board](https://github.com/isnow-git/openorchestra/projects) and [milestones](https://github.com/isnow-git/openorchestra/milestones) for live progress.

**Phase 1 progress** _(updated as each milestone closes)_

| Component | Status |
|---|---|
| Repository scaffolding | ✅ Done |
| Workspace structure & core types | 🔄 In progress |
| Provider trait abstraction | ⏳ Planned |
| Ollama provider implementation | ⏳ Planned |
| Anthropic / OpenAI provider implementations | ⏳ Planned |
| Template-based planner | ⏳ Planned |
| Cost-aware router (Ollama vs cloud) | ⏳ Planned |
| Minimal executor | ⏳ Planned |
| First end-to-end example | ⏳ Planned |

**What does NOT work yet:** semantic caching, hybrid retrieval, multi-provider routing, distributed execution. These are scheduled for later phases.

---

## Tech stack

| Concern | Choice | Rationale |
|---|---|---|
| Language | Rust 1.94+ | Performance, type safety, no GC pauses on hot paths. |
| Async runtime | Tokio | De facto standard, excellent ecosystem. |
| Local LLM | [Ollama](https://ollama.com) | Easy local model management, OpenAI-compatible HTTP API, no Python required. |
| Cloud LLMs | Anthropic, OpenAI (pluggable) | Available behind feature flags; not required to use the project. |
| HTTP server (example) | actix-web | Maximum throughput for the reference example. |
| HTTP client | reqwest | Stable, well-supported, async-native. |
| Vector store | Qdrant (default), pgvector (alternative) | Qdrant has a native Rust client and best-in-class filtering. |
| Embeddings (local) | candle | Pure Rust, no Python dependency. |
| Cache | Redis | Battle-tested, supports both exact and vector search. |
| Tracing | tracing + OpenTelemetry | Structured, async-aware, exportable. |
| Serialization | serde + serde_json | Standard. |

See [docs/adr/](docs/adr/) for the full set of architecture decisions and their justifications.

---

## Contributing

Contributions, ideas, and critique are welcome. This is a learning project as much as it is a software project, so questions and suggestions are especially valued.

Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request, and follow the [Code of Conduct](CODE_OF_CONDUCT.md).

---

## License

OpenOrchestra is released under the [MIT License](LICENSE). You are free to use, modify, and distribute it, including for commercial purposes, provided you retain the copyright notice.

---

## About

Built by **Simon Villers** ([@isnow-git](https://github.com/isnow-git)) as part of an ongoing exploration of LLM systems engineering.

This project is part of my portfolio. If you are a recruiter or engineer interested in discussing the design choices, I am happy to walk through them — feel free to open an issue or reach out on [LinkedIn](https://www.linkedin.com/in/simon-villers/).
