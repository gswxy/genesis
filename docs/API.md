**English** · [简体中文](API.zh-CN.md)

# Public API v1

Base [https://gswxy.com/api/genesis/](https://gswxy.com/api/genesis/world). A local instance defaults to `http://127.0.0.1:19541/api/genesis/`. Append the paths below. Public resources accept GET and HEAD without credentials. There is no public mutation or WebSocket command interface. Unless specified, data is UTF-8 JSON. Data from different requests may be from adjacent commits. Match `worldId`, `tick` and the supplied terrain tick. Reject backward steps and unexpected identities.

```bash
base=https://gswxy.com/api/genesis
curl -fsS "$base/world" > observation.json
curl -fsS --compressed "$base/terrain" > terrain.json
curl -fsS "$base/patch/32896" > patch.json
curl -fsS "$base/data.csv" > observations.csv
curl -fsS "$base/chain.ndjson?from=0" > first-page.ndjson
```

## Resources

`before` is an exclusive unsigned upper bound. Omit it for the newest page. For earlier pages pass the smallest returned cursor as `before`. `from` is inclusive. For later links use the largest tick plus one. IDs start at 1. Positions start at 0. Use a JSON decoder that preserves 64-bit integers for seeds, words and counters. The seed itself is a decimal string.

| GET | Content and cursor |
| --- | --- |
| `health` | Status, world ID, tick, public flag, last checkpoint, update time and residuals. Staleness yields 503. |
| `world` | Immutable manifest, current summary, file list, rules history, classifier and project link. |
| `frame?since=T` | Summary plus all occupied points `[id,index,length,charge,phase]`. Same tick returns 204. |
| `terrain?since=T` | Row-major byte layers. Height, free, fluid, fixed, trace and half power clip at 255. Normally updated every four steps, up to 16 under load. Same terrain tick returns 204. |
| `patch/I` | Exact field, illumination, occupied structure, connection endpoints and relevant in-flight packets in a clipped 17 × 17 region around I. |
| `structure/ID` | Birth, first source, family, depth, active or terminal record, last paid scan if available, first 128 direct children, up to 64 ancestors and 512 recent trace entries. `refresh` signals a transient view change. |
| `families` | Current transfer-depth histogram, up to 64 oldest extant and 64 recently ended families. |
| `family/ID?before=N` | Up to 128 members in descending structure ID within the specified root family. |
| `events?before=T` | Events for the latest 128 event ticks, descending. Preserve order within each step for the digest. |
| `replay/T` | A recorded milestone with `before`, `at`, `after` and event-time terrain. A neighboring view may be null, including at the current tip. |
| `trend?before=T` | Up to 128 summaries, oldest to newest within page. |
| `data.csv?before=T` | Up to 2,048 summaries in ascending step order, integer amounts and milliseconds, fractional world seconds. |
| `chain.ndjson?from=T` | Up to 512 compact hash links ordered by increasing tick. |
| `witnesses?before=N` | 32 or fewer candidates in descending `second.id` order, with addresses and expenditure. |
| `maintenance?before=N` | 128 most recent operational records by descending `seq`. |
| `snapshots?before=T` · `snapshot/T` | Up to 128 permanent indices with SHA-256, then binary checkpoint for an indexed tick. Transient local saves are private. |
| `origin/FILE` | `world.json`, `rules.json`, `plan.json`, `beacon.json`, `initial.bin`, `terrain.csv`, `SHA256SUMS`. |

## Field conventions

- `updatedMs`, `createdMs` and `realMs` are Unix milliseconds. `elapsedMs` measures recorded runtime through the last committed step. `calendarMs` includes downtime. `offlineMs=max(0,calendarMs−elapsedMs)` includes launch latency and uncommitted fractions at shutdown. This is a step-based approximation, not a measurement of every network outage. `actualRate` uses runtime, `calendarRate` uses calendar time. Both divide executed world duration by measured time and can be null at genesis.
- `structures` counts occupied sites. `totalStructures` counts all IDs. `ledger.ended` counts terminations. Phases 0, 1, 2 and 3 mean active, low, dormant and terminated. `confirmedLife=0` expresses lack of verified life. `census.unclassified` overlaps all current activity phases. `period` counts observed activity regimes. `copies`, `chains` and `inherited` are cumulative classifier counts. `chainStep` and `chain` identify the latest key record, which can lag `stateHash`.
- `pools` gives the order for `ledger.stock.pool`. `residual` contains mass error then energy error. Point colors, display interpolation and shading carry no ledger information. Trace actions 1–8 denote sleep, wake, sampled move, deposit, local addition, damage, changed write and separation. Movement samples retain only moves on steps divisible by 16. Reconstruct missing detail with the CLI.

## Access policy

A 204 response has no body. Handle malformed input (400), unavailable or unrecorded paths (404), unsupported method (405), awaiting launch (425), rate limit (429), proxy outage (502/504) and unavailable service (503) separately. Show the time of the last good snapshot on failure. Never interpolate past missing observations. Poll frames every 4–6 seconds only while visible and reuse `since`. Wait at least 30 seconds between terrain requests. Back off on errors. Use GitHub release archives for bulk downloads.

The gateway limits aggregate reads to 48 requests/s with burst capacity. Large downloads share 3 requests/s, a six-stream limit and 1 MiB/s per stream. The writer admits at most four simultaneous database readers at the HTTP layer. Limits can be reduced for availability without altering physical rules. Fields unrelated to research and operational secrets are excluded.

## Machine-readable contract

[OpenAPI 3.1](openapi.json) describes the 18 GET paths. Install jsonschema 4.18+ in a virtual environment and run `python3 tools/check_api.py --base https://gswxy.com/api/genesis/` for a read-only contract check. When no structure exists the report names the untestable routes. This is a compatibility check. Use the [archive and chain verifiers](VERIFICATION.md) for scientific evidence.
