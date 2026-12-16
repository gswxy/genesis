**English** · [简体中文](ARCHITECTURE.zh-CN.md)

# Architecture and invariants

```text
public plan + signed round  ──>  origin files and checkpoint 0
                                       │
                     single owner  <───┘
                    immutable input
                           │
                  local plans in parallel
                           │
             ordered settlement and reconciliation
                           │
             ┌─────────────┴─────────────────┐
         observer                         core hash
             └─────────────┬─────────────────┘
                     SQLite commit
                           │
              secondary receipt → position pin
                           │
         read-only views, history, verified checkpoints
                    │                   │
                browser         external witness
```

Only the owner takes steps. Viewing, classifying and witnessing have no return path to the interpreter. Wall-clock access, memory limits, I/O, credentials, network and error reporting stay out of the transition function. There is one public commitment. Other instances use independent seeds and are marked local. The lifecycle command only resumes.

## Module map

| Source | Responsibility |
| --- | --- |
| [lib.rs](src/lib.rs) | Integer fields, sparse structures in an ordered map, random addressing, geometry, stocks and state hashing. |
| [dynamics.rs](src/dynamics.rs) | A fixed-size instruction pass per structure. Rayon workers read one immutable input. A signal register never reads the detector. |
| [settlement.rs](src/settlement.rs) | Stable arbitration, packet delivery, external input, heat, wear, connection integrity, material return, rollback and reconciliation. |
| [evidence.rs](src/evidence.rs) · [view.rs](src/view.rs) | Transfer detector, paid scans, phased census, milestone predicates, live and terrain projections. |
| [manifest.rs](src/manifest.rs) · [beacon.rs](src/beacon.rs) | Launch commitment, pinned BLS key, seed, UTC and Beijing clocks, terrain, archive integrity and independent initial reconstruction. |
| [persistence.rs](src/persistence.rs) · [runtime.rs](src/runtime.rs) | Exclusive lock, sealed snapshots, checkpoints, replay to the committed cursor, time and tiered retention. |
| [chain.rs](src/chain.rs) · [archive.rs](src/archive.rs) · [receipts.rs](src/receipts.rs) | Versioned SQLite journal, event evidence, descent indices, key-state links and separate per-step receipts. |
| [service.rs](src/service.rs) · [api.rs](src/api.rs) | Timed worker, bounded read access, resource cutoffs and authenticated operational checks. |
| [main.rs](src/main.rs) · [cli.rs](src/cli.rs) · [controls.rs](src/controls.rs) · [windows.rs](src/windows.rs) · [bench.rs](src/bench.rs) | Offline experiments, replay, interpretation checks, cost measurement and explicit provisioning. |
| [observer.html](examples/observer.html) · [tools](tools) | Standalone web viewer, independent Python verifier, tests, audit and publication tools. |

## Reproduction boundary

- The core uses integer arithmetic. Overflow checking is on in release builds. Only the addressed mixer and documented fixture permutation use intentionally modular products. Memory and couplings are clipped. Age, address geometry, identifiers and balances have explicit bounds. The clock and archive counters stop before their representable limits. A 16-symbol ceiling, four orthogonal contacts, one occupied structure per site and finite input constrain possibilities. There is no independent population target.
- The core digest is SHA-256 of the ASCII rules identifier followed by the bincode 1 serialization of Core. Canonical enumeration uses ordered maps and deterministic scheduling of conflicting requests. The snapshot signs no identity by itself. Its byte layout is `LATTICE` and byte 1, then 32 bytes of SHA-256 over the uncompressed body, then the Zstandard stream containing the rules, classifier, core and detector. Recompression can alter file bytes. The snapshot loader limits decompression to 256 MiB. Verify the independently obtained file digest before opening.
- Active observations can be regenerated from a checkpoint. Limited explanatory data in memory is not a substitute for the full journal. Raw sensor inputs, actions and trajectory details are recoverable by deterministic replay where the same execution semantics have been verified. Real times, host load, access patterns, geometry shading, ratio displays and floating-point benchmark durations are outside the core hash. Verify resource units as exact integers. Compare timing distributions descriptively. Never accept a fuzzy state hash.
- A 161-step test with different traversal orders, 1, 8 and 16 workers, classification disabled, and a restart with a live connection and a packet in flight produced the same state. Two x86-64 systems also agreed at 8,192 steps. The experiments do not establish bitwise equivalence on every architecture, compiler, operating system, serialization revision or future optimization. On mismatch, preserve both snapshots, build IDs and the earliest diverging step.

## Runtime and storage

The writer commits the time cursor, state and observer digests, genealogy, samples, important event windows and links in a single SQLite transaction. On a save step the file is synced and verified before its index is committed. The secondary receipt and external position pin follow the primary transaction. A crash may leave the primary one step ahead. A larger gap, a receipt ahead of the primary, a bad origin, incorrect mount, missing required volume or conflicting pin blocks startup. See [recovery](RECOVERY.md).

When step computation uses over 70% of its target time, the owner cuts publication to one frame per four steps and caches terrain longer. If a deadline is missed, the next interval follows the finished step without simulated catch-up. The resource guard saves and halts near its safety thresholds. Host CPU time never becomes an energy charge or a reason to discard a structure.
