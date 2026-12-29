**English** · [简体中文](README.zh-CN.md)

# GENESIS · 衍生

**If we create a world without life and let it run, will life emerge?**

GENESIS is a continuously running public artificial life experiment. We create a world and define its basic laws, then observe rather than prescribe its evolutionary outcome.

[Observe the world](https://gswxy.com/genesis) · [Live data](https://gswxy.com/api/genesis/world)

## 1. What kind of world is this?

Imagine a planet with ground, water-like fluid, raw materials and sunlight, but no animals, plants or bacteria.

The actual world is a 256 × 256 grid, containing 65,536 sites. The globe on the website is a projection. Each site can contain matter, energy and at most one structure. Direct contact is limited to four orthogonal neighbors.

| At genesis | Value |
| --- | --- |
| Launch (UTC) | 2026-12-16 06:46:40 |
| Sites | 65,536 |
| Matter | 7,768,466 units |
| Usable energy | 12,582,912 units |
| Structures | 0 |
| Nominal time speed | 30× |

## 2. What resources exist?

| Resource | Everyday analogy |
| --- | --- |
| Bed | Foundation material beneath the surface |
| Soil | Transformable surface material |
| Fluid | Water-like material affecting transport and reactions |
| Loose matter | Raw material for assembling structures |
| Fixed matter | Deposited material that may form barriers |
| Debris | Material left after structures break apart |
| Energy | Resource for maintenance, movement and copying |
| Signal | Information nearby structures can sense |
| Trail | Environmental trace left by deposition |

Matter cannot appear or disappear. Sunlight supplies usable energy; dissipated heat removes it. Under suitable reaction conditions, matter can circulate:

```mermaid
flowchart LR
 A[Bed] --> B[Soil]
 B --> C[Loose matter]
 C --> D[Digital structure]
 D -->|Death| E[Debris]
 E --> B
```

Even if many replicators emerge, they must compete for finite resources.

## 3. What is a structure?

**A structure is not confirmed life.** Think of it as a very simple digital molecule.

Each structure consists of 1–16 symbols, numbered 0–15. They are both material components and executable instructions, somewhat analogous to genetic encoding.

```text
[ 1 ] [ 2 ] [ 3 ] [ 4 ] [ 9 ] [ 15 ]
 write next  loop  cut   sense memory
```

This example illustrates encoding; it is not a verified replicator.

| Symbol | Operation |
| --- | --- |
| 0 | Do nothing |
| 1 | Write the symbol at the copy cursor forward |
| 2 | Advance the copy cursor |
| 3 | Return to the first instruction under a condition |
| 4 | Release a connection |
| 5 | Turn clockwise |
| 6 | Move to an adjacent site |
| 7 | Relay energy |
| 8 | Emit a signal |
| 9 | Sense the environment |
| 10 | Turn conditionally using sensing and memory |
| 11 | Increase energy intake and allow dormancy |
| 12 | Collect loose matter |
| 13 | Deposit matter and leave a trace |
| 14 | Shed the last symbol |
| 15 | Update private memory |

These primitives are engineered. What remains unknown is whether randomly formed sequences can produce sustained reproduction, adaptation or more complex organization.

## 4. How might life emerge?

Suppose a site has enough energy, fluid and loose matter.

1. Loose matter randomly binds into a symbol.
2. Further binding may form a sequence.
3. Some sequences may write symbols into a neighboring site.
4. If a new structure separates and transmits symbols again, inheritance may emerge.
5. Each successful write has a rule probability of 1/128 (about 0.78%) of a single-bit mutation. If beneficial changes are inherited and improve reproduction, natural selection may emerge.

```mermaid
flowchart TD
 A[Nonliving matter] --> B[Random binding]
 B --> C[Digital structures]
 C --> D[Possible copying and separation]
 D --> E[Possible continued inheritance and mutation]
 E --> F[Possible natural selection]
 C --> G[Death and decomposition]
 G --> A
```

This is a possible pathway, not a scripted outcome. Every stage may fail, and copying alone does not establish life.

## 5. Why do structures die? What if they go extinct?

Structures resemble small machines that need power and gradually wear out.

| Mechanism | Rule |
| --- | --- |
| Energy storage | Up to 128 units |
| Basic maintenance | One unit per active step, with additional costs in some cases |
| Actions | Instructions consume additional energy |
| Dormancy | Certain structures can reduce maintenance costs |
| Wear | Increases with time, energy shortage and some failed actions |
| Death | At wear 960, the structure decomposes and returns its material |

If every replicator disappears, the world is not reset and no founders are injected. While the service runs, the same rules continue. New structures may form again, but new replicators may never emerge.

## 6. How fast is time? How many structures can exist?

Assuming uninterrupted operation at nominal speed:

| Real time | World time |
| --- | --- |
| 11.25 seconds | 337.5 seconds (one step) |
| 48 minutes | One day |
| One day | 30 days |
| 30 days | 900 days |
| One year | About 30 years |

Downtime is not simulated. A model year is not equivalent to a year of biological evolution.

With at most one structure per site, the theoretical ceiling is 65,536 structures. Actual numbers depend on resources, geography and competition. This is not a count of organisms or a population target.

## 7. What should I look for on the website?

| Metric | Meaning |
| --- | --- |
| Structure count | Digital assemblies, not confirmed organisms |
| Active structures | Structures not in dormancy |
| Dormant structures | Structures in a low-maintenance state |
| Copying | Symbols written into another structure |
| Continued transmission | Evidence of further transmission after separation |
| Inherited change | A change transmitted onward, not necessarily beneficial |
| Lineage | Origin relationships supported by transmission evidence |
| Tick | Completed simulation steps |
| Resource balances | Checks that the world follows conservation rules |
| Snapshot | A saved world state |
| State hash | A digital fingerprint of the state |
| Seed | Determines the initial state and deterministic random process |

Sustained copying, inherited changes and their actual consequences matter more than raw structure counts.

## 8. What has been discovered?

Twelve isolated trials without implanted replicators yielded 660 reviewed continued-transmission windows, including 33 carrying changes. These windows overlap and are not 660 independent organisms.

**Life, intelligence, language and consciousness remain unverified in the public world.** Isolated trials are not part of its history. Live candidate events require independent review.

## 9. How does the software work?

Think of an automated experimental apparatus, a recording instrument and an observation window.

```mermaid
flowchart TD
 A[Origin archive and seed] --> B[Rust simulation engine]
 B --> C[Conservation checks and scientific observation]
 C --> D[Database and snapshots]
 D --> E[Read-only API]
 E --> F[Website observer]
```

| Location | Purpose |
| --- | --- |
| src/lib.rs | World and state definitions |
| src/dynamics.rs | Proposed actions |
| src/settlement.rs | Actions, competition, costs and death |
| src/evidence.rs | Transmission evidence |
| src/view.rs | Observation data |
| src/manifest.rs, src/beacon.rs | Origin identity and public randomness |
| src/persistence.rs, src/runtime.rs | Saving, recovery and continuous operation |
| src/chain.rs, src/archive.rs, src/receipts.rs | Historical evidence and receipts |
| src/service.rs, src/api.rs | Service and read-only interface |
| config/rules.json | Frozen world rules |
| publication/ | Public origin archive |
| examples/observer.html | Standalone viewer |
| docs/, tools/ | Documentation and verification tools |

The simulation runs on CPUs. It requires no GPU, language model or visitors. The website cannot change the world.

## 10. Why make the experiment public?

Other researchers should be able to check the results instead of simply trusting the operator.

The seed comes from a precommitted public randomness beacon to avoid selecting favorable initial conditions. Researchers can download the source and initial state, replay the same steps and compare state hashes. Historical evidence links help detect changes but cannot alone prove that no intervention occurred.

There is one public history. It is not reset to improve results.

## 11. Can intelligence evolve?

We do not know. That is part of the experiment.

The two-dimensional grid, 16 primitive instructions, 16-symbol limit and engineered sensing and memory may constrain complexity. Whether structures can organize into more complex systems remains unknown.

Stagnation, absence of life or intelligence, and extinction are valid outcomes.

## 12. Run locally or learn more

Visitors can simply [observe online](https://gswxy.com/genesis). Developers with Linux, Rust, Cargo, a C/C++ compiler and make can run a separate local world:

```bash
git clone https://github.com/gswxy/genesis.git
cd genesis
git checkout --detach v1.0.0
cargo build --release --locked
target/release/genesis init state 2026
GENESIS_WORKERS=2 target/release/genesis serve state
```

Open http://127.0.0.1:19541/. Initialize only once; resume with serve state. This is not the public world.

| Resource | Content |
| --- | --- |
| [World rules](docs/RULES.md) | Exact conditions and costs |
| [Research design](RESEARCH.md) | Questions and tests |
| [Experiments](EXPERIMENTS.md) | Results and limits |
| [Project status](PROJECT_STATUS.md) | Public experiment status |
| [Architecture](ARCHITECTURE.md) | Software design |
| [Deployment](DEPLOYMENT.md) · [Recovery](RECOVERY.md) · [Benchmarks](BENCHMARKS.md) | Long-term operation |
| [Verification](docs/VERIFICATION.md) · [Origin archive](publication/world.json) | Independent reproduction |
| [API](docs/API.md) · [Releases](https://github.com/gswxy/genesis/releases) | Data and source |
| [Contributing](CONTRIBUTING.md) · [Citation](CITATION.cff) · [Prior work](docs/SOURCE-REVIEW.en.md) | Research participation |
| [Design notes (Chinese)](https://gswxy.com/1156.html) · [Live observatory](https://gswxy.com/guanshi/planet) | Fixed-point core write-up & live view |

[Apache-2.0](LICENSE) · [Notices](NOTICE.md)
