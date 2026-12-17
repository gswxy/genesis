**English** · [简体中文](README.zh-CN.md)

# GENESIS · 衍生

**Can organization persist when every copy has to be built out of local matter?**

GENESIS is a long-running, public artificial life experiment. A single server advances a finite digital world from an initial state with no organisms, bound instructions, inherited strategies or stored experience. Local light, movement, binding, wear and competition change the world even when nobody is watching. A browser can inspect the same history at different scales.

[Observe the planet](https://gswxy.com/genesis) · [Current data](https://gswxy.com/api/genesis/world) · [Releases](https://github.com/gswxy/genesis/releases) · [Verify a claim](docs/VERIFICATION.md)

> **Natural origin of life remains unverified.** A structure in these data is a physical record in the model. A verified sequence of transfers is evidence about copying. It does not on its own establish life, intelligence or consciousness.

## Understand the world in three minutes

Imagine a planet without life. We define how matter moves, energy is spent, and small structures form and break apart. Then we let it run and observe whether persistent, reproducing organization emerges.

This is not a game or an LLM role-playing simulation. It is a public, reproducible artificial life experiment. The world advances even without visitors, while its service is running.

| Question | Plain-language answer |
| --- | --- |
| How large is it? | 256 × 256 sites (65,536 total). The globe is a projection of a two-dimensional world. |
| What exists initially? | Bedrock, soil, fluid, loose matter and energy; no structures or life. |
| What is a structure? | A material assembly of 1–16 digital symbols, analogous to a simplified digital molecule, not confirmed life. |
| What do symbols do? | Each encodes a basic operation, such as movement, sensing, writing or releasing a connection. |
| How do structures form? | Under suitable local conditions, loose matter can randomly bind into symbols and sequences. |
| How might evolution occur? | Some sequences may write symbols into neighboring sites. Changes may occur and may be transmitted again. |
| Why do structures die? | Maintenance and actions cost energy. Wear eventually breaks structures into debris. |
| Are resources unlimited? | Matter is conserved. Sunlight adds usable energy; dissipated heat removes it. |
| How fast is time? | Nominally 30×; one real day corresponds to about 30 world days. Downtime is not simulated. |
| What if everything dies? | No reset or founder injection. The running world continues under the same rules. |

### From matter to possible life

```mermaid
flowchart TD
 A[Nonliving matter and energy] --> B[Local random binding]
 B --> C[Digital structures]
 C --> D[Energy expenditure and instructions]
 D --> E[Possible copying and mutation]
 D --> F[Wear and decomposition]
 E --> G[Possible inheritance and natural selection]
 F --> A
```

This is a possible pathway, not a scripted evolutionary trajectory or an established result from the public world.

### The 16 basic operations

| Code | Operation | Code | Operation |
| --- | --- | --- | --- |
| 0 | Pass | 8 | Emit signal |
| 1 | Write symbol forward | 9 | Sense |
| 2 | Advance copy cursor | 10 | Conditional turn |
| 3 | Loop control | 11 | Seal, allow dormancy |
| 4 | Release connection | 12 | Collect matter |
| 5 | Turn clockwise | 13 | Deposit matter |
| 6 | Move | 14 | Shed last symbol |
| 7 | Relay energy | 15 | Update private memory |

These are engineered primitives, not evidence that life has learned these behaviors. Actions remain constrained by resources, space and costs. See the [exact rules](docs/RULES.md).

### Reading the observations

| Metric | Meaning |
| --- | --- |
| Structure count | Number of digital assemblies, not a count of living organisms. |
| Active and dormant | Operational states, not states of consciousness. |
| Continued transmission | Symbols are transmitted again after separation; evidence relevant to copying. |
| Inherited change | A difference is transmitted onward; it need not be beneficial. |
| Tick | A completed simulation step. |
| State hash and snapshot | A digital fingerprint and saved state for independent verification. |

**Scientific status:** isolated trials have shown continued transmission and persistence of changes. Life, intelligence and consciousness remain unverified in the public world. Candidate events are not scientific conclusions.

### How the software fits together

```mermaid
flowchart TD
 A[Origin archive and random seed] --> B[Rust simulation engine]
 B --> C[Conservation checks and scientific observer]
 C --> D[SQLite history and snapshots]
 D --> E[Read-only API]
 E --> F[Web observer]
```

| Location | Purpose |
| --- | --- |
| `src/lib.rs` | World, matter, structures and state definitions |
| `src/dynamics.rs` | Proposed local actions |
| `src/settlement.rs` | Actions, conflicts, resource accounting and termination |
| `src/evidence.rs` | Copying and transmission evidence |
| `src/persistence.rs`, `src/runtime.rs` | Saving, recovery and continuous operation |
| `src/api.rs`, `examples/observer.html` | Read-only interface and standalone viewer |
| `config/rules.json` | Frozen rule configuration |
| `publication/` | Public launch plan and world identity |
| `docs/`, `tools/` | Technical documentation, verification and testing |

Visitors can [observe the world online](https://gswxy.com/genesis) without installing anything. Developers and researchers can continue to the technical and reproducibility sections below.

## Research question

Digital evolution experiments can start with an existing replicator or with a substrate capable of generating one. GENESIS studies the second case. Can fragments assemble, pay for their maintenance, pass on a change after separation, or use traces of past inputs when they act? How much can geography, independent origin, common descent and measurement bias explain? [Research design](RESEARCH.md) lays out competing explanations and tests.

The experiment has no success deadline, fitness leaderboard, population target or prescribed form of intelligence. Stagnation, loss, dormancy and silence are admissible outcomes. The owner never introduces a founder, replaces an identity, picks a favorable seed or restarts the world to improve a result. A change to a published physical, hereditary, resource or clock rule requires separate authorization and a public record.

## How the world works

| Property | Frozen design for v1.0.0 |
| --- | --- |
| Space | 256 × 256 finite sites with four-way local contact. The globe is a projection. The seam and poles add no neighbors. |
| Time | 337.5 simulated seconds per committed step, 256 steps per day, target real interval 11.25 seconds. Nominal 30×. Downtime contributes no steps. |
| Resources | Closed integer material inventory. Energy enters as absorbed sunlight. Dissipated heat leaves the usable budget. Stored and in-flight units each have one owner. |
| Structure | A bounded sequence of 1–16 four-bit symbols per occupied site. Connectivity, storage, sensing, wear, movement and paid reactions depend on the local state. |
| Inheritance | Material is bound symbol by symbol. A write may introduce a bit change. Addition, loss, repetition, termination and detachment affect subsequent behavior. Private registers start clear. |
| Evidence | Detector `chain-1` follows addresses, ordered writes, debits, separation and a second complete transmission. Observer labels grant no ability or resource. |

At each settled step the software checks `mass = initial mass` and `available energy = initial energy + absorbed sunlight − dissipated heat`. An independent full recount runs every 64 steps and on snapshot checks. Failure preserves evidence and stops advancement. See [the exact rules and costs](docs/RULES.md), [configuration](config/rules.json) and [architecture](ARCHITECTURE.md).

The Rust core reads an immutable state in parallel and resolves conflicts in a stable order. A separate observer writes evidence in the same SQLite transaction as the step cursor. Zstandard snapshots, a separate position guard and secondary commit receipts support recovery. Axum exposes read-only data. The standalone [viewer](examples/observer.html) needs no remote assets. Simulation needs no visitors, language model, GPU or inference API.

## Run locally

Use 64-bit Linux, Rust stable with Cargo, a C/C++ compiler, make and Python 3.11+ for the optional tools. The reference build used Rust 1.100.1. Start with two CPU workers, 2 GiB available for the runtime and several GiB of free build and data space. Persistent storage grows with the history. See [sizing and benchmarks](BENCHMARKS.md) before committing to a long run.

```bash
git clone https://github.com/gswxy/genesis.git
cd genesis
git checkout --detach v1.0.0
cargo build --release --locked
g=target/release/genesis
"$g" init state 2026
GENESIS_WORKERS=2 "$g" serve state
```

Open the [local viewer](http://127.0.0.1:19541/). End the service with Ctrl+C. Run `serve state` again to continue. Initialization is one-time only. [Deployment](DEPLOYMENT.md) includes Compose, a Linux service and resource settings. [Recovery](RECOVERY.md) covers backup generations, failure evidence, safe restoration and hardware changes.

## Genesis and public data

**Launched** · 2026-12-16T06:46:40.108Z · [Public world](publication/world.json) `553698bf4336f19a3e60387df962f60a`. Round 34866742, seed `6869874312799903830`, initial mass 7,768,466, usable energy 12,582,912. Initial structures and life both zero.

The source tag is frozen before the draw. [The launch archive](https://github.com/gswxy/genesis/tree/main/publication) holds the plan once announced and the identity once born. Before launch the data service returns 425. The [stable release](https://github.com/gswxy/genesis/releases/tag/v1.0.0) packages the exact source, initial terrain, energy distribution, signed randomness, snapshot, verification tools and test artifacts. The [manifest](https://gswxy.com/api/genesis/origin/world.json) records the immutable world ID, UTC and Beijing dates, release, source hash, rules, RNG, seed and original ledger. No pre-launch record forms part of this history.

The announced plan commits to a single future drand quicknet round. SHA-256 over a fixed domain, round number and signature digest yields one 64-bit seed. Once launched, the world can run without the beacon. [Verification instructions](docs/VERIFICATION.md) explain how to check the independent publication time, BLS proof, source tar, initial state and consecutive history links. SHA-256 links support comparison against a retained reference. They cannot establish that the operator never intervened.

| Resource | Content |
| --- | --- |
| [JSON](https://gswxy.com/api/genesis/world) · [CSV](https://gswxy.com/api/genesis/data.csv) | Identity, latest budgets, activity, actual clock and sampled evolution. |
| [Events](https://gswxy.com/api/genesis/events) · [Maintenance](https://gswxy.com/api/genesis/maintenance) | Dated observations, candidates and operational records. |
| [Chain](https://gswxy.com/api/genesis/chain.ndjson?from=0) · [Snapshots](https://gswxy.com/api/genesis/snapshots) | Public links starting at genesis and retained binary checkpoints. |
| [API](docs/API.md) · [OpenAPI](docs/openapi.json) | Read limits, units, cursors and machine-readable schemas. |

## Reproduce a result

For a short independent experiment, stop the local viewer before checking its data. The following runs replay the first 128 steps of **your local seed** with different schedules. They create separate files and cannot advance the service.

```bash
g=target/release/genesis
"$g" verify state
"$g" check-archive state/origin
GENESIS_WORKERS=1 "$g" replay state/origin 128 one.bin events.jsonl
GENESIS_WORKERS=8 "$g" replay state/origin 128 eight.bin
"$g" check-snapshot one.bin
"$g" hash one.bin
"$g" compare one.bin eight.bin
cargo test --release --locked
python3 tools/smoke.py
python3 tools/recovery.py
python3 tools/results.py
```

To reconstruct published history, obtain the separately released `origin-v1.0.0.tar.gz`, `genesis-v1.0.0.tar.gz` and `SHA256SUMS`. Follow [the archive procedure](docs/VERIFICATION.md) before passing the extracted `origin` directory to `replay`. Use the difference between two recorded ticks as the step count. Compare the resulting state hash to the externally saved record. The published [example windows](EXPERIMENTS.md) include both endpoints for causal checks.

## Results and limits

| Evidence | What has been tested |
| --- | --- |
| **A · Engineering** | 15 Rust tests, 28 black-box checks, 48 hardware workload cases, recovery across volumes, isolated access checks and browser tests. |
| **B · Controlled continuity** | Across 32 known-sequence runs the detector found continued transmissions in all 32. The stricter fixture-specific review retained 115 windows in 31 runs, including seven inherited changes in four runs. Blocked-channel and empty comparisons yielded zero. |
| **C · Isolated, unseeded** | The first version made no external writes in six trials. The revised rules yielded 660 reviewed two-transfer windows across 12 trials, including 33 carrying a change. Windows overlap. Six trials were held out. |
| **C · Published world** | No isolated result counts here. Live labels are candidates until independently reviewed. See [project status](PROJECT_STATUS.md). |

The [full report](EXPERIMENTS.md) includes disrupted and permuted controls, exclusions, failed reviews and original inputs. A controlled paired exposure changed an action under identical final input through a private memory trace. Beneficial learning, open-ended complexity, evolved neural networks and cognition remain unverified. A stronger life claim would require evidence of maintained boundaries, self-maintenance, renewal, independent reproduction and consequential inherited differences across generations.

A finite alphabet, a 16-symbol limit, a two-dimensional lattice and a narrow detector shape these findings. The deterministic integer transition has been compared on two x86-64 systems and several worker counts. Other hardware, compiler versions and parallel strategies need explicit verification. Timing, rendering, compressed bytes and floating-point summaries need separate treatment from the exact core digest. No multi-year uptime is claimed.

## Prior work, contribution and citation

The implementation is original. The [source review](docs/SOURCE-REVIEW.en.md) compares [Vivere](https://github.com/skelinn/vivere), [ALIEN](https://github.com/chrxh/alien), [cuBFF](https://github.com/paradigms-of-intelligence/cubff) and the [related study of self-replicators](https://arxiv.org/abs/2406.19108). It documents the exact revisions, licenses, borrowed ideas and limits of comparison. Third-party code is listed in the [dependency inventory](docs/DEPENDENCIES.md).

Read [Contributing](CONTRIBUTING.md), [Security](SECURITY.md), [Roadmap](ROADMAP.md) and [Changelog](CHANGELOG.md). To cite this work use [CITATION.cff](CITATION.cff) and include the source commit, rule and detector versions, world ID, step range, evidence digest and access date.

GENESIS contributors (2026). *GENESIS · 衍生. An open artificial life experiment on finite digital matter* (v1.0.0). [Software and evidence](https://github.com/gswxy/genesis/releases/tag/v1.0.0).

[Apache-2.0](LICENSE) · [Notices and scope](NOTICE.md)
