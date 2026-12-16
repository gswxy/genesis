**English** · [简体中文](BENCHMARKS.zh-CN.md)

# Throughput, durability and capacity

**Scope.** These are isolated workloads. No measured or synthetic trial time is credited to the published experiment. The [raw matrix](validation/release-performance.jsonl) and [hardware record](validation/qualification.json) identify the executable and limits. The [earlier matrix](validation/performance-with-readings.jsonl) remains available for comparison.

## Host and method

Tests used a shared Linux server with two Xeon E5-2690 v4 CPUs, two NUMA nodes and 128 GiB of installed memory. Each batch ran in a read-only, network-isolated container under a non-root user. CPU quota was three core equivalents, memory 2 GiB, GPU access absent. Eight local workers used separate cores. Sixteen local workers included siblings. Mixed placement spanned both nodes. NUMA CPU and memory sets were constrained together. Rust 1.100.1, release profile, overflow checks, locked dependencies, x86-64.

Each of 48 cases uses seed 20261216, one new process and 256 steps. Cases are dry silence, active matter without a fixture, 512 simple, 2,048 dense, 64 long words and 2,048 structures competing for 512 centers. Each step runs the detector, compresses changes and the ledger and syncs the cursor. Every eight steps four concurrent loopback clients parse a compact HTTP frame and verify its tick. Step 160 seals and reads back a full snapshot. The grid totals 6,144 responses and 334,971,600 response bytes including headers. This measures synthetic subscriptions on the same host. It excludes public TLS, geographical latency and the full SQLite writer.

## Measurement results

For each group the rate columns give the median and minimum of 12 case rates. Each subsequent column takes the **largest** corresponding per-case value. Durations include I/O, observations and snapshot steps. A single sample per case does not estimate inter-run variance. All 48 inventory errors were zero. Hashes matched across all four worker placements for every fixture and size.

| Workers · placement | Median Hz | Min Hz | Median ms | P95 ms | P99 ms | Max ms | Peak RSS KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 8 · local | 186.10 | 124.35 | 5.151 | 16.491 | 30.542 | 379.759 | 45,000 |
| 8 · mixed | 185.88 | 106.31 | 6.816 | 15.035 | 72.700 | 275.580 | 46,276 |
| 16 · local | 244.62 | 148.54 | 4.500 | 11.964 | 20.893 | 333.540 | 45,420 |
| 16 · mixed | 204.90 | 99.51 | 7.227 | 15.420 | 46.718 | 257.185 | 45,592 |

| Fixture · eight local workers | 256² Hz | 512² Hz | 256² P99 ms | 512² P99 ms |
| --- | ---: | ---: | ---: | ---: |
| Silent | 580.3 | 180.5 | 4.665 | 22.020 |
| Active | 452.8 | 188.2 | 6.058 | 10.505 |
| Simple | 322.5 | 184.0 | 12.042 | 14.410 |
| Dense | 279.7 | 149.3 | 12.047 | 19.195 |
| Complex | 381.3 | 180.2 | 5.184 | 11.908 |
| Contention | 175.8 | 124.4 | 20.155 | 30.542 |

The host's one-minute load measured 6.37 before, peaked at 13.16 among the samples and ended at 7.37. Available memory stayed above 69 GiB. Sampled ten-second memory pressure was zero. These are coarse observations on a shared host. They cannot attribute all load or exclude effects on other clients.

## Durable runs

The [server run](validation/release-durability.jsonl) took 363.62 s for 8,192 steps on 256² with SQLite, saves and eight workers. Inclusive median, P95, P99 and maximum were 37.434, 81.390, 188.748 and 1,451.368 ms. [111 snapshots](validation/release-restore.json) verified. Seed 4013 matched 32 samples on an i7-8700 through step 8,192. The [longer test](validation/endurance.jsonl) used an earlier schema with the same rules for 65,536 steps in 4,574.13 s. All 1,024 full checks passed. [Migration](validation/endurance-storage.json) from 3 to 4 on a copy reproduced the same [result](validation/endurance-restore.json) and 263 snapshots. Its median, P95, P99 and maximum were 55.436, 150.300, 247.859 and 3,781.774 ms. These timed exercises omit live secondary receipts and external traffic. Their simulated clocks represent 256 model days in the longer case.

The 11.25 s interval allows 7.875 s before the 70% publication threshold. The smaller map and eight workers limit cost on a shared host. Slower execution reduces the measured rate. The world never skips updates.

## Growth scenarios

SQLite measured 766,439,424 bytes before migration. Linear scenarios use 7,680 steps per day and 365 days per year. Database only.

| Sample | MiB/day | 1 year GiB | 3 years | 5 years | 10 years |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0–65,536 | 85.7 | 30.53 | 91.60 | 152.66 | 305.32 |
| 57,344–65,536 | 180.3 | 64.28 | 192.84 | 321.39 | 642.79 |

Retained snapshots totaled 291,039,414 bytes. At 1.72 MB per permanent checkpoint every 8,192 steps add about 0.55 GiB/year plus events. Review capacity before 600 GiB of primary usage, allow 2–4 TiB for secondary versions, receipts and restores, and expand before reaching the free-space alert. Rates, copy-on-write overhead and contention can change. Never delete scientific history for space. See [retention](RECOVERY.md).

```bash
python3 tools/storage.py
python3 tools/results.py
bash tools/bench.sh new-results
target/release/genesis init isolated 4013
target/release/genesis exercise isolated 65536
target/release/genesis verify isolated
```

Set `GENESIS_LOCAL_8`, `GENESIS_LOCAL_16`, `GENESIS_MIXED_8` and `GENESIS_MIXED_16` to CPU lists for your machine. Otherwise only unbound runs are attempted. Configure memory affinity and quotas separately. The release includes `endurance-snapshots.tar.gz` with the 20 permanent test snapshots and 1,047 links.
