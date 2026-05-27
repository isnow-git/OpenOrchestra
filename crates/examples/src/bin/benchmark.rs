//! Pipeline benchmark harness.
//!
//! Runs a corpus of annotated prompts through the full Phase 1
//! pipeline (`TemplatePlanner` → `Router(MockProvider)` →
//! `Executor`), records per-prompt classification / token / cost
//! results to a JSONL file, and prints a summary table.
//!
//! Measures the quantitative gate criteria from ADR-0009
//! (`docs/adr/0009-validation-gate-for-phase-2.md`).
//!
//! ## Usage
//!
//! ```bash
//! cargo run -p openorchestra-examples --bin benchmark -- \
//!     --corpus crates/examples/corpus/default.json \
//!     --output bench-results.jsonl
//! ```
//!
//! Optional `--baseline path/to/prior.jsonl` enables side-by-side
//! comparison.
//!
//! ## Determinism
//!
//! The JSONL output is intentionally **byte-identical across runs**
//! when the corpus is unchanged: per-prompt latency is excluded
//! from the JSONL (it lives in the printed summary instead). Per
//! ADR-0009 the determinism criterion targets the JSONL output, not
//! the summary stats which depend on wall-clock timing.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use openorchestra_core::{
    cost::{Cost, TokenUsage},
    pricing::StaticPricing,
};
use openorchestra_executor::Executor;
use openorchestra_llm::{providers::mock::MockProvider, router::Router};
use openorchestra_planner::{
    EmbeddingClassifier, HashingNgramEmbedder, IntentClassifier, KeywordClassifier, TemplatePlanner,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
struct CorpusEntry {
    id: String,
    prompt: String,
    expected_intent: String,
}

/// JSONL-serialized per-prompt result. Latency is intentionally
/// omitted so the file is byte-identical across runs (ADR-0009
/// determinism criterion).
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct BenchResult {
    id: String,
    expected_intent: String,
    picked_intent: String,
    correct: bool,
    prompt_tokens: u64,
    completion_tokens: u64,
    cost_micros: u64,
    outcome: String,
}

#[derive(Debug, Clone, Copy)]
enum ClassifierKind {
    Keyword,
    Embedding,
}

impl ClassifierKind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Keyword => "keyword",
            Self::Embedding => "embedding",
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum EmbedderKind {
    Ngram,
    /// Only honored when the binary is built with the
    /// `embedding-classifier` feature. Without the feature, selecting
    /// `bert` is a hard error at startup.
    Bert,
}

impl EmbedderKind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Ngram => "ngram",
            Self::Bert => "bert",
        }
    }
}

struct Args {
    corpus: PathBuf,
    output: PathBuf,
    baseline: Option<PathBuf>,
    classifier: ClassifierKind,
    embedder: EmbedderKind,
}

fn parse_args() -> Result<Args> {
    let mut corpus: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut baseline: Option<PathBuf> = None;
    let mut classifier: ClassifierKind = ClassifierKind::Keyword;
    let mut embedder: EmbedderKind = EmbedderKind::Ngram;

    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--corpus" => {
                corpus = Some(PathBuf::from(iter.next().context("--corpus needs a path")?));
            }
            "--output" => {
                output = Some(PathBuf::from(iter.next().context("--output needs a path")?));
            }
            "--baseline" => {
                baseline = Some(PathBuf::from(
                    iter.next().context("--baseline needs a path")?,
                ));
            }
            "--classifier" => {
                let value = iter.next().context("--classifier needs a value")?;
                classifier = match value.as_str() {
                    "keyword" => ClassifierKind::Keyword,
                    "embedding" => ClassifierKind::Embedding,
                    other => {
                        bail!("unknown --classifier value {other:?}; expected keyword|embedding")
                    }
                };
            }
            "--embedder" => {
                let value = iter.next().context("--embedder needs a value")?;
                embedder = match value.as_str() {
                    "ngram" => EmbedderKind::Ngram,
                    "bert" => EmbedderKind::Bert,
                    other => bail!("unknown --embedder value {other:?}; expected ngram|bert"),
                };
            }
            "--help" | "-h" => {
                print_usage();
                std::process::exit(0);
            }
            other => bail!("unknown argument {other:?}; run with --help"),
        }
    }

    Ok(Args {
        corpus: corpus.ok_or_else(|| anyhow!("--corpus is required"))?,
        output: output.unwrap_or_else(|| PathBuf::from("bench-results.jsonl")),
        baseline,
        classifier,
        embedder,
    })
}

fn print_usage() {
    println!("benchmark — pipeline benchmark harness");
    println!();
    println!("USAGE:");
    println!("  benchmark --corpus PATH [--output PATH] [--baseline PATH]");
    println!();
    println!("FLAGS:");
    println!("  --corpus      Path to the corpus JSON file (required)");
    println!("  --output      Path to write JSONL results (default: bench-results.jsonl)");
    println!("  --baseline    Path to a prior JSONL to diff against (optional)");
    println!("  --classifier  keyword (default) or embedding");
    println!("  --embedder    ngram (default) or bert (requires --features embedding-classifier)");
}

fn build_classifier(args: &Args) -> Result<Box<dyn IntentClassifier>> {
    match args.classifier {
        ClassifierKind::Keyword => Ok(Box::new(KeywordClassifier::new())),
        ClassifierKind::Embedding => match args.embedder {
            EmbedderKind::Ngram => Ok(Box::new(EmbeddingClassifier::with_default_exemplars(
                HashingNgramEmbedder::new(),
            ))),
            EmbedderKind::Bert => build_bert_classifier(),
        },
    }
}

#[cfg(feature = "embedding-classifier")]
fn build_bert_classifier() -> Result<Box<dyn IntentClassifier>> {
    use openorchestra_planner::default_exemplars;
    let embedder = openorchestra_planner::CandleBertEmbedder::default_model()
        .context("loading BERT embedder from HuggingFace Hub")?;
    // BGE-family embeddings are well-clustered (typical unrelated-text
    // similarity ≈ 0.65 – 0.75), so the 0.45 threshold the n-gram
    // baseline uses would accept nearly every prompt. 0.75 was picked
    // by sweeping the Phase 1.5 corpus — it's the best single
    // operating point on that twelve-prompt set, but the corpus is too
    // small to claim a tuned threshold. ADR-0010's *Follow-up actions*
    // calls out a proper held-out tuner that should replace this
    // hard-coded value.
    let mut builder = EmbeddingClassifier::builder(embedder).with_threshold(BERT_DEFAULT_THRESHOLD);
    for (intent, exemplars) in default_exemplars() {
        builder = builder.with_intent(*intent, exemplars);
    }
    Ok(Box::new(builder.build()))
}

#[cfg(feature = "embedding-classifier")]
const BERT_DEFAULT_THRESHOLD: f32 = 0.75;

#[cfg(not(feature = "embedding-classifier"))]
fn build_bert_classifier() -> Result<Box<dyn IntentClassifier>> {
    bail!(
        "--embedder bert requires the `embedding-classifier` feature. Rebuild with: \
         cargo run -p openorchestra-examples --features embedding-classifier --bin benchmark -- …"
    );
}

fn read_corpus(path: &PathBuf) -> Result<Vec<CorpusEntry>> {
    let display = path.display();
    let raw = fs::read_to_string(path).with_context(|| format!("reading corpus {display}"))?;
    let entries: Vec<CorpusEntry> =
        serde_json::from_str(&raw).with_context(|| format!("parsing corpus {display}"))?;
    if entries.is_empty() {
        bail!("corpus {display} contains no entries");
    }
    Ok(entries)
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = parse_args()?;
    let corpus = read_corpus(&args.corpus)?;

    let classifier: Box<dyn IntentClassifier> = build_classifier(&args)?;
    // Bypass the planner's internal classifier (which would
    // double-classify and, for the BERT embedder, double-load the
    // model). Drive `TemplatePlanner::plan_for_intent` directly from
    // the intent the bench just picked.
    let planner = TemplatePlanner::new();

    let mut results: Vec<BenchResult> = Vec::with_capacity(corpus.len());
    let mut latencies: Vec<Duration> = Vec::with_capacity(corpus.len());
    let mut total_overhead: Duration = Duration::ZERO;

    let overall_started = Instant::now();
    for entry in &corpus {
        let expected = entry.expected_intent.as_str();

        // Build a fresh executor per prompt so the mock state is
        // isolated. Synthetic Anthropic-style pricing for cost
        // arithmetic visibility.
        let mock = MockProvider::new()
            .with_name("router")
            .with_model("bench-mock-1")
            .returning_text("[bench-synth-response]")
            .with_usage(TokenUsage {
                prompt_tokens: 50,
                completion_tokens: 20,
            });
        let pricing = StaticPricing::new().with_rate(
            "router",
            "bench-mock-1",
            openorchestra_core::pricing::ModelRate {
                prompt_micros_per_million: 3_000_000,
                completion_micros_per_million: 15_000_000,
            },
        );
        let router = Router::builder().add_local_provider(mock).build();
        let executor = Executor::new(router, pricing);

        let started = Instant::now();
        let picked = classifier.classify(&entry.prompt);
        let plan = planner.plan_for_intent(picked, &entry.prompt)?;
        let outcome = executor.execute(plan).await;
        let elapsed = started.elapsed();
        latencies.push(elapsed);
        let correct = picked.as_str() == expected;

        match outcome {
            Ok(result) => {
                total_overhead += elapsed;
                results.push(BenchResult {
                    id: entry.id.clone(),
                    expected_intent: expected.to_owned(),
                    picked_intent: picked.as_str().to_owned(),
                    correct,
                    prompt_tokens: result.usage.prompt_tokens,
                    completion_tokens: result.usage.completion_tokens,
                    cost_micros: result.cost.micros(),
                    outcome: "success".into(),
                });
            }
            Err(err) => {
                results.push(BenchResult {
                    id: entry.id.clone(),
                    expected_intent: expected.to_owned(),
                    picked_intent: picked.as_str().to_owned(),
                    correct,
                    prompt_tokens: 0,
                    completion_tokens: 0,
                    cost_micros: 0,
                    outcome: format!("failure: {err}"),
                });
            }
        }
    }
    let overall_elapsed = overall_started.elapsed();

    write_results(&args.output, &results)?;
    print_summary(
        &args,
        &corpus,
        &results,
        &latencies,
        overall_elapsed,
        total_overhead,
    );

    if let Some(baseline_path) = args.baseline.as_ref() {
        print_baseline_diff(baseline_path, &results)?;
    }

    Ok(())
}

fn write_results(path: &PathBuf, results: &[BenchResult]) -> Result<()> {
    let display = path.display();
    let mut file = fs::File::create(path).with_context(|| format!("creating {display}"))?;
    for r in results {
        serde_json::to_writer(&mut file, r)?;
        writeln!(file)?;
    }
    Ok(())
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn print_summary(
    args: &Args,
    corpus: &[CorpusEntry],
    results: &[BenchResult],
    latencies: &[Duration],
    overall: Duration,
    total_overhead: Duration,
) {
    let total = results.len();
    let correct = results.iter().filter(|r| r.correct).count();
    let failures = results.iter().filter(|r| r.outcome != "success").count();
    let accuracy = if total == 0 {
        0.0
    } else {
        (correct as f64 / total as f64) * 100.0
    };

    let total_tokens: u64 = results
        .iter()
        .map(|r| r.prompt_tokens + r.completion_tokens)
        .sum();
    let total_cost = Cost::from_micros(results.iter().map(|r| r.cost_micros).sum());

    let (p50, p95) = percentiles(latencies);
    let mean_overhead = if total == 0 {
        Duration::ZERO
    } else {
        total_overhead / total as u32
    };

    println!("─── Benchmark summary ──────────────────────────────────────");
    println!("classifier   {}", args.classifier.as_str());
    println!("embedder     {}", args.embedder.as_str());
    println!("corpus       {}", args.corpus.display());
    println!("output       {}", args.output.display());
    println!("entries      {}", corpus.len());
    println!("results      {total} ({failures} failures)");
    println!("accuracy     {accuracy:.1}% ({correct}/{total} classifications correct)");
    println!("tokens       {total_tokens} total");
    println!("cost         ${total_cost}");
    println!("latency p50  {}", format_duration(p50));
    println!("latency p95  {}", format_duration(p95));
    println!("latency mean {}", format_duration(mean_overhead));
    println!("wall clock   {}", format_duration(overall));
    println!("────────────────────────────────────────────────────────────");
    println!(
        "ADR-0009 gate (informational, this corpus): accuracy ≥ 80% [{}], p50 ≤ 5ms [{}], p95 ≤ 25ms [{}]",
        gate_emoji(accuracy >= 80.0),
        gate_emoji(p50 <= Duration::from_millis(5)),
        gate_emoji(p95 <= Duration::from_millis(25)),
    );
}

const fn gate_emoji(passed: bool) -> &'static str {
    if passed {
        "OK"
    } else {
        "FAIL"
    }
}

fn percentiles(latencies: &[Duration]) -> (Duration, Duration) {
    if latencies.is_empty() {
        return (Duration::ZERO, Duration::ZERO);
    }
    let mut sorted: Vec<Duration> = latencies.to_vec();
    sorted.sort_unstable();
    let n = sorted.len();
    let p50 = sorted[n * 50 / 100];
    let p95_idx = (n * 95 / 100).min(n - 1);
    let p95 = sorted[p95_idx];
    (p50, p95)
}

fn format_duration(d: Duration) -> String {
    let micros = d.as_micros();
    if micros < 1_000 {
        format!("{micros}µs")
    } else if micros < 1_000_000 {
        format!("{:.2}ms", d.as_secs_f64() * 1000.0)
    } else {
        format!("{:.2}s", d.as_secs_f64())
    }
}

fn print_baseline_diff(baseline_path: &PathBuf, current: &[BenchResult]) -> Result<()> {
    let display = baseline_path.display();
    let raw =
        fs::read_to_string(baseline_path).with_context(|| format!("reading baseline {display}"))?;
    let baseline: Vec<BenchResult> = raw
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()
        .with_context(|| format!("parsing baseline JSONL {display}"))?;

    let by_id: std::collections::HashMap<&str, &BenchResult> =
        baseline.iter().map(|r| (r.id.as_str(), r)).collect();

    let mut changed = 0_usize;
    let mut new_correct = 0_isize;
    for cur in current {
        let Some(prev) = by_id.get(cur.id.as_str()) else {
            println!("[NEW]   id={}", cur.id);
            changed += 1;
            continue;
        };
        if **prev != *cur {
            println!(
                "[DIFF]  id={}  baseline={} now={}",
                cur.id,
                short(prev),
                short(cur),
            );
            changed += 1;
        }
        match (prev.correct, cur.correct) {
            (false, true) => new_correct += 1,
            (true, false) => new_correct -= 1,
            _ => {}
        }
    }

    println!("─── Baseline diff ──────────────────────────────────────────");
    println!("baseline file   {}", baseline_path.display());
    println!("baseline size   {}", baseline.len());
    println!("current size    {}", current.len());
    println!("changed entries {changed}");
    println!("net accuracy Δ  {new_correct:+}");
    println!("────────────────────────────────────────────────────────────");
    Ok(())
}

fn short(r: &BenchResult) -> String {
    format!(
        "intent={}, correct={}, tokens={}, cost={}",
        r.picked_intent,
        r.correct,
        r.prompt_tokens + r.completion_tokens,
        r.cost_micros,
    )
}
