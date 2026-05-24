<!--
Thank you for contributing to OpenOrchestra!

Please fill out the sections below so reviewers can understand the change.
For trivial PRs (typo fixes, comment-only changes), you may omit "Why" and
"How to verify" sections and add the label `kind: chore` directly.
-->

## What

<!-- A clear, focused summary of what this PR changes. One paragraph is usually enough. -->



## Why

<!--
Explain the motivation behind the change. Link to the issue this PR closes
or the ADR it implements. If this PR diverges from prior discussion, say why.
-->



## How to verify

<!--
Steps a reviewer can follow locally to confirm the change works.
Include exact commands, expected output, or screenshots where relevant.
-->

```bash
# example
cargo test -p openorchestra-llm
```

## Notes for reviewers

<!--
Anything that does not fit the sections above:
- design trade-offs considered but not taken
- open questions you want feedback on
- areas of the diff that are intentionally non-obvious
-->



## Checklist

<!-- Tick the relevant boxes by replacing [ ] with [x]. Skip the rest. -->

- [ ] Local checks pass (`cargo fmt --all -- --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace --all-features`)
- [ ] Public APIs in modified crates carry doc comments
- [ ] If an architectural decision is involved, an ADR is added or updated under `docs/adr/`
- [ ] If a new dependency is added, it is justified in the PR description
- [ ] If a breaking change is introduced, the changelog and version are updated

## Closes

<!--
Use the `Closes #N` syntax to auto-close the related issue(s) on merge.
Multiple issues can be listed.
-->

Closes #
