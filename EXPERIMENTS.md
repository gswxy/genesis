**English** · [简体中文](EXPERIMENTS.zh-CN.md)

# Validation report and reproduction protocol

**All records below come from isolated tests.** They do not initialize the public experiment. The single public timeline has its own identity, beacon, archive and [live ledger](https://gswxy.com/api/genesis/world). All reported outcomes describe a digital instruction system. No claim of verified life or intelligence is made.

## Registered inputs

[Protocol 1](validation/protocol-v1.md) is preserved in the baseline commit `717b4e2`. Its reference to an earlier instance is historical. All earlier instances are pre-launch tests. [Protocol 2](validation/protocol-v2.md) was recorded in `44a25b4` before the revised trials. Registration was in version control before public opening. The repository does not provide an independent third-party timestamp for those earlier registrations. All input lists and the negative baseline are retained.

- Each controlled arm uses seeds 1–32, a 64 × 64 lattice, 384 steps and two workers. The known word `1 2 3 4 5 7 11 9` faces east at the center. Each symbol costs the ordinary local binding budget. Compare the fixed sequence with a seeded permutation, the original with the external write channel disconnected, and an empty control. Only the disconnected diagnostic blocks an operation. No privileged copy instruction exists.
- Unseeded trials start with zero structures and no stored information, 256 × 256 sites and 4,096 steps with eight workers. Seeds are successive eight-digit hexadecimal words from the fractional part of π. Version 1 used six. Version 2 reran those six and added six held-out words. Each run has a 720-second simulation budget. All 274 primary runs finished. The longest v2 unseeded record was 43.43 s including associated validation work. Every reported inventory residual was [0,0].
- The first version produced **zero external writes** in 24,576 unseeded steps. Intake could barely cover basal cost. The candidate revision changed contact kinetics and the local trace update before freezing the rules. The repeated first six are development data. The last six are a limited holdout. Changing several mechanisms prevents assigning the difference to a single cause.

## Primary results

“Runs with chain” counts trajectories with at least one pair of complete transmissions. “Inherited” counts pairs carrying at least one first-leg edit into the next word. Overlapping windows are dependent. See [definitions](RESEARCH.md).

| Version · arm | Runs with chain | Runs with inherited edit | Complete transfers | Pairs | Inherited |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 · known | 32/32 | 30/32 | 5,352 | 5,263 | 141 |
| 1 · permuted | 2/32 | 0/32 | 24 | 21 | 0 |
| 1 · disconnected | 0/32 | 0/32 | 0 | 0 | 0 |
| 1 · empty | 0/32 | 0/32 | 0 | 0 | 0 |
| 1 · unseeded | 0/6 | 0/6 | 0 | 0 | 0 |
| 2 · known | 32/32 | 29/32 | 5,281 | 5,076 | 127 |
| 2 · permuted | 2/32 | 1/32 | 53 | 46 | 1 |
| 2 · disconnected | 0/32 | 0/32 | 0 | 0 | 0 |
| 2 · empty | 0/32 | 0/32 | 0 | 0 | 0 |
| 2 · unseeded | 12/12 | 10/12 | 912 | 660 | 33 |

All unseeded v2 outcomes, in registration order. The second set contributed 194 pairs and nine inherited edits.

| Seed | Split | Pairs | Inherited |
| --- | --- | ---: | ---: |
| `243f6a88` | Repeat | 47 | 4 |
| `85a308d3` | Repeat | 118 | 9 |
| `13198a2e` | Repeat | 204 | 7 |
| `03707344` | Repeat | 59 | 3 |
| `a4093822` | Repeat | 31 | 1 |
| `299f31d0` | Repeat | 7 | 0 |
| `082efa98` | Holdout | 21 | 1 |
| `ec4e6c89` | Holdout | 63 | 0 |
| `452821e6` | Holdout | 19 | 2 |
| `38d01377` | Holdout | 11 | 2 |
| `be5466cf` | Holdout | 52 | 2 |
| `34e90c6c` | Holdout | 28 | 2 |

## Window checks and limitations

[The interval reviewer](src/windows.rs) regenerates the original trajectory with one worker and reverse submission, verifies the endpoint and detector, saves the state immediately before the first write and tests four branches on isolated copies. The first branch must recover the same writes, identities, observer decision and end hash. The second blocks further writes by the original source. The third rotates its symbol word by one position. The fourth disables that source's writes after detachment. The last three look for matching time, from/to cells, source and target offsets, original and written symbols. IDs can change in a perturbed run. A match alone need not identify the same writer.

The reported `corroborated` test also requires source and length at the saved instant to match the word used at first write. Both legs must survive detachment control. The first leg must disappear after blocking and rotation. All 5,782 v2 records were examined. A **post hoc** stricter check also rejects windows in which either disrupted branch still contains the second leg. This cannot exclude every confound or prove complete independence.

| Arm | Windows | Distinct first transfers | Corroborated | Stricter | Stricter with inherited change |
| --- | ---: | ---: | ---: | ---: | ---: |
| Known | 5,076 | 4,316 | 5,060 | 5,055 | 127 |
| Permuted | 46 | 46 | 45 | 45 | 1 |
| Unseeded | 660 | 659 | 660 | 660 | 33 |

Sixteen known and one permuted record did not meet the first review standard. In particular, a source can change during the first step after its saved prefix. Five more known records retained a matching second leg under disruption. The permuted arm can still contain functional motifs. Its two positive trajectories are part of the result. A trajectory counts even if the original fixture did not initiate the pair. Restricting the first source to fixture ID 1 leaves 115 strict windows in 31 known runs, seven with inherited edits in four runs. This directly supports B.

The 660 unseeded witnesses involved 116 distinct source words. **655 of 660** started with a full 16-symbol source. Repeated short motifs, a hard length ceiling, shared ancestry and the narrow detection rule bias the sample. The observations support unseeded, continued digital transcription under these particular rules in isolation. They do not demonstrate sustained increases in complexity, adaptive fitness, autonomous biological life or cognition. No probability estimate for the public world follows from these data.

## Two short examples

In controlled seed 19 the original sequence pays for eight writes into ID 2, which detaches at tick 25. Its fifth symbol changed from 5 to 7. It writes the changed word into ID 10 from tick 26 and releases it at 50. For unseeded holdout `452821e6`, decimal 1160258022, IDs 23862 → 25015 → 26157 span steps 2923–3038. The ninth symbol changes from 5 to 7 and persists. Both intervals reproduce. The second example reports `skippedPrefix=1` because one additional pair in that interval began before the supplied snapshot. Reconstructing the full trajectory includes it. These examples were chosen after the trials to illustrate the mechanism. The tables include every run.

Download `review-examples.tar.gz` and `SHA256SUMS` from [the release](https://github.com/gswxy/genesis/releases/tag/v1.0.0). Run from the built repository root. Use a new output location for every command that creates evidence.

```bash
grep '  review-examples.tar.gz$' SHA256SUMS | sha256sum -c -
tar -xzf review-examples.tar.gz
(cd review-examples && sha256sum -c SHA256SUMS)
g=target/release/genesis
"$g" review review-examples/controlled-start.bin review-examples/controlled-end.bin review-a
"$g" review review-examples/unseeded-start.bin review-examples/unseeded-end.bin review-b
"$g" trace review-examples/unseeded-start.bin 116 25015
```

## Reproduce every group

```bash
cargo test --release --locked -- --nocapture
cargo build --release --locked
g=target/release/genesis
python3 tools/smoke.py
python3 tools/recovery.py
python3 tools/results.py
"$g" controlled trials-b
"$g" unseeded trials-c
for arm in trials-b trials-c
do
  "$g" challenge "$arm" "$arm-first"
  "$g" verify-variation "$arm" "$arm-edits"
  "$g" all-windows "$arm" "$arm-windows"
done
```

Recreate the older baseline from its own source in a separate directory. Its snapshot header deliberately fails version 2 checks.

```bash
mkdir baseline
git archive 717b4e2 | tar -x -C baseline
(cd baseline && cargo run --locked --release -- controlled control-v1)
(cd baseline && cargo run --locked --release -- unseeded unseeded-v1)
```

The `validation` directory contains a JSONL row per input and version, first-window diagnostics, variation checks, aggregate per-run window reviews, timing, recovery and placement records. Release archives named `isolated-*.tar.gz` contain the original runs and Zstandard-compressed change traces. `windows.tar.gz` has all per-pair JSONL including empty files for zero counts. `pre-*.tar.gz` contains 5,021 distinct saved prefixes. Numbered tarballs are independent archives and extract into common directories. The archive checksums, state hashes and raw-data rescans provide complementary tests.

```bash
sha256sum -c EXPERIMENT-SHA256SUMS
mkdir trials
for bundle in isolated-*.tar.gz pre-*.tar.gz windows.tar.gz
do
  tar -xzf "$bundle" -C trials
done
python3 tools/results.py --windows trials/windows
python3 tools/check_trials.py trials
```

## Experience and physiology

In [a paired test](src/tests.rs) two instances with different prior exposures had identical current fields, heading and last reading 64. With instruction 15 their memories were +29 and −7, ending on cells 331 (east) and 298 (north). Replacing the update with a pass left both memories at zero and both ended at 331. Saving and resuming reproduced the action. Other tests exercise occlusion, sensing costs, independence of neighboring registers, lack of copied private memory, field depletion, wear, maintenance during dormancy, wake with the same ID, return of material and persistence of external traces after termination. These are controlled demonstrations. Learning a beneficial strategy, a neural world model and open-ended complexity have no verified result.

## Engineering checks

The [qualification record](validation/qualification.json) lists the 15 Rust tests and the 28 black-box checks on the release candidate. The [recovery procedure](RECOVERY.md) and [benchmarks](BENCHMARKS.md) give limits and failure cases. A rebuild of the original baseline reproduced all 134 primary rows except for execution time. The final verifier regenerated all 140 v2 trajectories and compared all 5,782 window records and 5,021 prefix files byte for byte. A local session interruption during that second comparison required restarting the unfinished comparisons, using the existing input list. No replacement seed was drawn.

The integrated site was tested through a separate gateway with an isolated data volume. Desktop and touch-emulated Chrome checks covered rotation, pinch, surface and structure detail, sensing, closed and extant families, recent changes, earlier and later frames, bookmarks, interruption, cached observation, reconnection, day and night styles and return navigation. The site suite passed 121 tests. The operational bridge rejected missing authorization, wrong origin and rate changes. Its isolated checks covered replay, a checkpoint, cooldown and a restored backup receipt. The 18 public GET paths were checked against the [schema](docs/openapi.json) using the final binary. The standalone Compose deployment ran with a compatible local Debian-based runtime and the embedded HTML matched the distributed file. Browser emulation is not a test of every physical handset.

## Resume an offline comparison

[The replay queue](tools/replay_queue.py) accepts trusted, sealed start/end pairs on a separate machine or offline working directory. The example uses the two published intervals above. No schedules are installed. A worker can only check, replay or compare local files. Its input plan pins the executable, endpoints and step size. The online writer does not read this queue.

```bash
q=tools/replay_queue.py
python3 "$q" init comparison review-examples/controlled-{start,end}.bin \
  review-examples/unseeded-{start,end}.bin --chunk 32
python3 "$q" run comparison --chunks 1
python3 "$q" pause comparison
python3 "$q" status comparison
python3 "$q" resume comparison
```

Each invocation takes an exclusive owner lock. Pause is cooperative between chunks. For long jobs repeat `run` while the status remains `resumable`. Use `resume` after a pause or resolved interruption. An atomic progress file records each verified chunk and completed interval. Restarting may repeat the last uncommitted chunk. A checksum or endpoint mismatch stops review. Preserve the failure record and compare against a trusted copy. The CLI compares both the core and detector. The [smoke test](tools/smoke.py) covers two overlapping jobs, pausing, a damaged checkpoint, recovery of that test file and completion.

Limits are 32 pairs, 256 MiB total input, 64 MiB per snapshot, 16,384 steps per pair, 512 per chunk, at most 256 chunks per invocation, two worker threads, a 2 GiB address-space ceiling per child and 180 seconds per subprocess by default. Run in a disposable directory under an unprivileged account. The queue assumes trusted local control files. A checkpoint comparison verifies agreement between endpoints. Use `review` separately for causal tests.
