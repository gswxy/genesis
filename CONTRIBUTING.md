**English** · [简体中文](CONTRIBUTING.zh-CN.md)

# Contributing to GENESIS

We welcome reproductions, counterexamples, bug reports, performance analyses and documentation fixes in English or Chinese. Use an [issue](https://github.com/gswxy/genesis/issues) to describe the question. Use a pull request for a reviewable change. Report security concerns [privately](SECURITY.md).

## The boundary of a contribution

A merge affects the development tree. The single published experiment has a separate approved binary, version, rule fingerprint and deployment process. Contributors cannot deploy to the owner service. An independent world must use its own identity and clearly distinguish itself from the public history. Keep all alterations and interventions on separate copies.

- For an observation, give the world ID, tag, classifier, first and last step, evidence source, checksum and exact command. Include null results, skipped prefixes, adverse outcomes and confounds. Keep primary observations separate from retrospective analysis.
- For a behavior claim, describe a falsifiable criterion, an appropriate comparison, the unit of replication, the input budget and how selection effects were handled. Register changes in advance of new trials. Avoid equating a counter with a cognitive ability.
- For a change, explain its effect on physics, deterministic scheduling, persistence, migration, public data and previous results. Include a regression test and update both document languages together. Separate refactoring from rule changes. Keep generated credentials, local data, site code and unrelated resources out of the repository.

## Before review

```bash
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --release --locked
cargo build --release --locked
python3 tools/notices.py | diff -u docs/DEPENDENCIES.md -
python3 tools/recovery.py
python3 tools/smoke.py
python3 tools/results.py
```

Use English commit subjects. Keep tests offline where possible. Add the relevant [trial](EXPERIMENTS.md) or [benchmark](BENCHMARKS.md) for a change in computational behavior. Preserve old protocols and evidence when publishing corrections. Every proposal requires tests and human review before acceptance. No unattended rule upgrade is permitted. Contributions are submitted under [Apache-2.0](LICENSE) with compatible third-party notices.
