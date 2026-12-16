**English** · [简体中文](VERIFICATION.zh-CN.md)

# Independent origin and history verification

## Public commitment

There is one published plan. Before its round, compare `publication/plan.json` in the [public repository](https://github.com/gswxy/genesis/tree/main/publication) to the timestamped commitment asset on [GitHub Releases](https://github.com/gswxy/genesis/releases). Preserve a copy and its SHA-256. Check the **hosting service's publication time** against `scheduledUtc`. A timestamp embedded in a file or Git commit alone does not prove early publication. No test seed or initial state from another instance is a fallback. If a relay is unavailable the plan still designates the same round.

The plan binds release version, source commit, exact raw source tar hash, rules, configuration, fingerprint, the [drand quicknet](https://api.drand.sh/v2/beacons/quicknet/info) chain and BLS public key, one future round R and the derivation below. Its scheduled Unix time in seconds is `1692803367 + 3*(R−1)`. The plan creator requires more than 90 seconds of lead time. The canonical plan bytes are Rust serde_json pretty output without a trailing newline.

1. Decode the 48-byte signature. The Rust verifier checks the fixed group key, G1 signature and SHA-256 of the unsigned 64-bit big-endian round using the domain in [beacon.rs](../src/beacon.rs). Its regression vector is round 30,000,000. A public relay supplies the signed bytes and cannot choose an alternative signature without passing the group check.
2. Concatenate ASCII `GENESIS/v1/quicknet`, one zero byte, the eight big-endian round bytes and SHA-256 of the decoded signature. Take SHA-256 and read its first eight bytes as an unsigned big-endian integer. The project uses the full 64-bit result with no condition on the generated world.
3. Rebuild height, material, light and the empty initial state using the [rule specification](RULES.md). The world ID is the first 32 lower-case hex characters of SHA-256 over UTF-8 `GENESIS/1/{createdMs}/{planSha256}/{initialHash}`. Seed and physics reproduce the initial state. The archival ID also binds the clock and plan.

## Check the archive

Use the [stable release](https://github.com/gswxy/genesis/releases/tag/v1.0.0) for the two named tarballs and checksum list. Run from a trusted checkout of the tagged source. Obtain `publication/world.json` independently from the public main branch after launch. The frozen tag predates the beacon and cannot itself include the later result.

```bash
grep -E '  (origin|genesis)-v1[.]0[.]0[.]tar[.]gz$' SHA256SUMS | sha256sum -c -
tar -xzf origin-v1.0.0.tar.gz
(cd origin && sha256sum -c SHA256SUMS)
cargo build --release --locked
g=target/release/genesis
"$g" fingerprint
"$g" check-archive origin
"$g" hash origin
"$g" check-snapshot origin/initial.bin
python3 tools/verify_origin.py origin --bin "$g" --source genesis-v1.0.0.tar.gz
```

For a second copy from the experiment site, download only the enumerated files. Then compare against a previously obtained manifest or add `--expected publication/world.json` to the Python check. The script independently reconstructs every cell, the uncompressed initial body hash and core digest using only the Python standard library. With `--bin` it additionally checks BLS and the full decoded snapshot through the trusted executable. Without that option a matching derivation **does not authenticate the beacon**.

```bash
mkdir origin-web
for name in world.json rules.json plan.json beacon.json terrain.csv initial.bin SHA256SUMS
do
  curl --fail --silent --show-error --retry 4 "https://gswxy.com/api/genesis/origin/$name" -o "origin-web/$name"
  sleep 1
done
python3 tools/verify_origin.py origin-web --bin "$g" --expected origin/world.json
diff -r origin origin-web
```

`sourceSha256` covers the exact uncompressed Git tar with the published prefix and commit in the pax header. Generic GitHub-generated source archives may use other encodings or prefixes. The rule fingerprint hashes these files in order, each preceded by an eight-byte big-endian byte count.

```text
config/rules.json
src/lib.rs
src/dynamics.rs
src/settlement.rs
Cargo.lock
```

```bash
git archive --format=tar --prefix=genesis-v1.0.0/ v1.0.0 | sha256sum
gzip -dc genesis-v1.0.0.tar.gz | sha256sum
```

The rule fingerprint is narrower than the source archive. It isolates physical changes. Both have to be checked. Use the released tar for authoritative bytes if Git versions differ. The binary checksum identifies one build. Compiler and linker environments can change executable bytes.

## Verify a history segment

A link is emitted at step zero, every 64 steps and at other key events. The [payload](../src/chain.rs) contains the previous link, core hash, ID, step, simulated milliseconds, Unix milliseconds, cumulative runtime, rules and fingerprint, ordered event names, event digest, mass and energy and structure count. SHA-256 covers compact UTF-8 JSON in field order. Event records use key-sorted compact JSON preserving array order. The first previous digest is 64 zeros. The [Python verifier](../tools/verify_chain.py) also checks event values, timing, contiguous coverage at all regular anchors and the CSV budget.

```bash
python3 tools/verify_chain.py origin/world.json first-observation \
  --capture https://gswxy.com/api/genesis/ --bin "$g"
"$g" check-chain origin first-observation/chain.ndjson
python3 tools/verify_chain.py origin/world.json next-observation \
  --capture https://gswxy.com/api/genesis/ --prior first-observation/tip.json --bin "$g"
```

One capture is limited to 2,048 links. Repeating with `--prior` advances to the next available segment. No further directory appears if no key event is due. Each [monthly evidence release](https://github.com/gswxy/genesis/releases) collects dated chain bundles computed by the separate witness workflow. Its [index](https://github.com/gswxy/genesis/blob/observations/evidence/latest.json) provides the external tip, asset SHA-256 and preceding reference. Retain an independent copy. For an extracted bundle, pass the trusted previous tip using `--prior` for subsequent segments and `--expected` followed by the recorded terminal link hash. The first bundle begins at step zero.

To reproduce physics, replay exactly the difference between published ticks. Compare the core hash with the trusted target and compare observer state if both files are available. Use `review` on a pair 1–16,384 steps apart to challenge local transmission claims. For longer histories, start at a preceding permanent checkpoint. A missing prefix means an earlier checkpoint is necessary. Never use a future extrapolation as evidence of an observed event.

**Trust limits.** The chain helps expose edits relative to retained evidence. It cannot by itself prove continuous operation, rule out privileged manipulation, verify wall-clock accuracy, or prevent a coordinated rewrite of all copies. Events between regular anchors, uncommitted data and operational metadata require additional evidence. The repository and site share an operator. A third party that retains digests and replays states provides stronger independent scrutiny.
