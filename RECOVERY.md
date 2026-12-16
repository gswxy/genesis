**English** · [简体中文](RECOVERY.zh-CN.md)

# Storage, faults and recovery

**Preserve the newest consistent history.** Changes in population, prolonged silence and unfavorable outcomes are never grounds to restore an older state. An interrupted service may resume only its latest reliably recorded cursor. Never use elapsed downtime to invent ticks.

## What must survive

| Location relative to a protected data root | Contents |
| --- | --- |
| `vault/origin/` and `vault/world-id` | Immutable archive and world identity. Keep the preannounced plan, signed round and frozen source on independent media. |
| `vault/timeline.sqlite` and SQLite sidecars | FULL synchronous WAL transactions. Includes committed position, observation state, links, milestone windows, statistics, structures, descent, actions, scan evidence and maintenance. Never copy the main file alone from a live service. |
| `vault/checkpoints/` | Compressed core and detector including in-flight resources, sleep, links, cursors, private memory, wear, coupling, seed, counters and ledger. There are no separate optimizer files or mutable RNG tapes. |
| `anchor/` | Separate commitment, ID and atomic position guard outside the primary vault. Do not replace them with older files. |
| Secondary `receipts/`, `images/`, `proofs/`, `versions/` | Per-step hashed receipts, read-only replicas, successful restore receipts and the exact executable. The receipt book and any WAL files form one unit. |
| `reports/backup.json`, external history releases | Last verified restoration and independent comparison points. Public downloads intentionally omit management secrets and host settings. |

## Retention and health

1. Commit every step. Store a full checkpoint after 900,000 elapsed wall milliseconds since the last save or 160 executed steps, whichever comes first at a step boundary. Important first events and every 8,192 steps are permanent, as is tick zero. Immediately save on clean shutdown. For ordinary saves keep the latest four, every save for 24 hours, hourly buckets through day seven, and daily buckets through day 90. The main timeline and event evidence stay in place.
2. Preserve one link and a compressed summary every 64 steps and on key changes. Record the preceding, current and following view around a key event, with the event-time surface. Lifetime records keep distinct formation and termination, causal transfer evidence and the last paid reading. Sample movement at steps divisible by 16. Independent replay is needed for full action-level timelines.
3. The [Btrfs example](deploy/btrfs-archive.sh) sends a read-only snapshot to another mounted filesystem hourly. It first performs a full transfer, then uses verified parents. It creates a separate writable restore, runs `audit-tip` or `verify`, checks ID, binary and both budgets, and writes a durable receipt only after success. Full verification runs on the first transfer and during 01:00 UTC on the first day of each month, or when explicitly requested. Never use this script on untrusted writable directories or reuse filesystem snapshots as a second running world.
4. Retain two verified source parents, 48 recent secondary generations, one daily bucket within 31 days, one monthly within 731 days and one per older year. Failed evidence is never promoted or silently removed. Review failures and replace degraded hardware. Two volumes on one host do not protect against destruction of the whole machine. The external witness captures public scientific data, not a complete private system backup.
5. The [monitor](deploy/watch.py) verifies identity, plan, age, position, ledger, storage and backup freshness. A stale world fails its HTTP health check. Escalate a missing verified backup after 2.5 hours. The official primary warns at 100 GiB of free space. Automatic responses are restricted to resource protection, publication throttling, process supervision, saving and verification. Never edit a living state to relieve resource pressure.

For the archive example, install the reviewed script and environment file as administrator-owned files. Configure `GENESIS_BASE`, `GENESIS_SECONDARY`, the numeric non-root `GENESIS_UID` and `GENESIS_GID`, and `GENESIS_BINARY_SHA256`. Require both mounts before execution. The base needs `vault` as a Btrfs subvolume plus `mirrors`, `reports` and `services/genesis`. The secondary needs `images`, `proofs` and `versions`. The writer needs access to the separate receipt book. The archive requires Btrfs privileges, a process lock, setpriv, Python and space for a test restore. The read-only monitor runs without elevated privileges.

## Fault procedure

1. A normal process restart uses the same volume. The writer holds an exclusive file lock, verifies the origin, reads the last committed position, verifies its snapshot, runs forward only to that cursor and matches the core and detector digests. It checks the external pin and secondary receipt. A single missing secondary receipt after a primary commit can be filled after verification. A mismatch fails closed. No service startup path can call initialization.
2. On a hard fault, leave the writer stopped. Preserve the original media, failure marker, journal, external anchor, versions, logs and independent digests. Obtain a consistent read-only image. Never edit the production SQLite tables or delete a fault marker to force progress. Investigate the last consistent cursor on a new writable copy.
3. Use the exact archived executable. The commands below assume a fresh writable clone named `restored` and a consistent copy of the separate receipts named `book` with no production bindings in the shell. Compare their last step with the latest trustworthy independent record. Never use the current public volume as the output of `recover-copy`.

```bash
g=target/release/genesis
"$g" check-archive restored/origin
"$g" verify restored
"$g" recover-copy restored book
"$g" verify restored
"$g" export-chain restored reconstructed.ndjson
"$g" check-chain restored/origin reconstructed.ndjson
```

4. Recovery replays only to the final secondary receipt and checks its state, detector, time and link at each recorded step. A reconstructed working copy carries a non-serving marker. Do not remove it as a shortcut. Reconcile independent hashes and the operator record first. If the last primary commit may exceed the secondary by one step, preserve and recover that primary evidence. If exact continuity cannot be established, report the gap and remain halted. Any exceptional production restoration needs a documented, reviewed maintenance decision.
5. For hardware replacement, stop the old owner after a final verified commit, fence its restart, copy the complete data, binding, receipts, executable and required deployment configuration through a protected channel. Verify the new copy in isolation at the same tick. Reattach the existing identity only after matching hashes and ensuring there is one writer. Rotate operational secrets separately. Recheck observation, external link, downtime and backup receipts. Never run two machines as concurrent owners.

## Upgrades and evidence

Schema revisions 1–4 add maintenance, sensor sample persistence and a live transfer-depth index. Only additive schema migration is exercised. Old rule versions require their own executables. Test each change against restored data and fixed inputs, comparing hashes, clocks, classification and conservation before any operator review. Archive previous versions and migration evidence. Rule changes, including physical, hereditary, resource and clock changes, require separate explicit authorization and a permanent record. Never change a published verdict retroactively.

[The failure harness](tools/recovery.py) exercises actual process termination, single-owner enforcement, damaged snapshots, altered links and events, low space, wrong and missing volumes, schema migration, receipt corruption, stale history and recovery. The [hardware reconstruction](validation/hardware-reconstruction.json) starts at step 119 and matches the recorded step 207 on a separate volume. A forced container exit also resumed without a new identity. These tests do not emulate every power-loss or device-controller failure.
