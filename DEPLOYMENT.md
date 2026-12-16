**English** · [简体中文](DEPLOYMENT.zh-CN.md)

# Running an independent world

The website publishes one canonical history. The commands here create an explicitly **local** world on an independent volume. They never import the official runtime identity. Downloaded archives can be verified and replayed offline. The executable requires no model, GPU, account, telemetry endpoint or network service to advance.

## Build and run on Linux

Use a 64-bit Linux host, Rust stable (validated with Rust 1.100.1), Cargo, a C/C++ toolchain, make, Git and Python 3.11+ for the scripts. SQLite is bundled. Allow several GiB for source, native compilation and initial data. Use one to eight workers for a small test. The public deployment has eight workers and a 2 GiB container limit. Size persistent storage from [the measurements](BENCHMARKS.md).

```bash
git clone https://github.com/gswxy/genesis.git
cd genesis
git checkout --detach v1.0.0
cargo build --release --locked
cargo test --release --locked
g=target/release/genesis
"$g" init state 2026
GENESIS_WORKERS=4 "$g" serve state
```

Open [the local material atlas](http://127.0.0.1:19541/). The standalone viewer is compiled into the binary and requires no remote assets. Stop with Ctrl+C and resume with `serve state`. Keep the same data path. Run `verify state` on a stopped instance or a consistent restore copy. The optional third argument to `init` changes the real-time interval only for a local experiment. Never run an initialization command on startup.

## Container or system service

[Compose](deploy/compose.yaml) mounts the local binary and initialized state, rejects absent host paths and uses a read-only root filesystem. Build with a glibc compatible with the image. Check `ldd target/release/genesis` and verify the image digest locally. Stop the standalone process before using the container. A non-root account owning the data is required.

```bash
export GENESIS_UID="$(id -u)" GENESIS_GID="$(id -g)"
docker compose -f deploy/compose.yaml config --quiet
docker compose -f deploy/compose.yaml up -d --wait
curl -fsS http://127.0.0.1:19541/api/genesis/health
docker compose -f deploy/compose.yaml stop
```

Alternatively, copy [observer.service](deploy/observer.service) into the system service directory after creating a matching system account and adapting the binary and mounted state paths. Do not point multiple launchers at different copies of one history. The listener defaults to loopback. Keep it private and expose only an HTTPS allowlist of the [read-only paths](docs/API.md). Disable proxying of request bodies, cookies, authorization headers and user-supplied operational headers to read endpoints.

| Setting | Behavior |
| --- | --- |
| `GENESIS_WORKERS` | Integer 1–16, default 8. Rayon workers are separate from small I/O pools. Respect any smaller host budget. |
| `GENESIS_BIND` | Default `127.0.0.1:19541`. The convenience health command checks the default port. |
| `GENESIS_DISK_RESERVE_MIB` | Minimum free space before a safety halt. Default 1,024 MiB, deployment example 2,048 MiB, public policy 40 GiB on either data device. |
| `GENESIS_RSS_LIMIT_MIB` | Process RSS safety threshold, default 1,400 MiB. Set below the cgroup hard limit. |
| `GENESIS_RECEIPTS` | Optional empty directory on another device at initialization. Once bound, required for every startup. |
| `GENESIS_KEY_FILE` | Optional owner-only secret file for local operational access. Absence disables privileged calls. Never commit or expose it. |
| `GENESIS_BACKUP_STATUS` | Read-only receipt emitted after a successful secondary restore test. |
| `GENESIS_PLAN_SHA256` · `GENESIS_ANCHOR` | Publication binding and independent position directory. Leave unset for a local world. |

## Operations of the published experiment

A preannounced [commitment](docs/VERIFICATION.md) binds the source and future beacon. A single provisioning command validates its pinned hash, timing, public key and signed round, creates an exclusive anchor and records the empty initial state. It runs only once. Every boot thereafter checks the binding and resumes without accepting a new seed, clock or environment parameter. Neither a GitHub merge nor a website rebuild deploys a new engine. Published deployment examples use generic paths and contain no infrastructure secrets.

The public website provides a fourth, separate view of the same data. It uses its existing administrative login for operational status, isolated committed-range verification and immediate checkpointing. Access checks stay on the server. Cookies and query parameters convey no secret for the engine. The public backend cannot plant, accelerate, revive, retune, rewind or select a starting world. No administrator action can select an advantageous lineage.

The optional [API contract check](tools/check_api.py) uses Python jsonschema 4.x. It reads public resources only. Check archive integrity separately. Server-side verification tests and UI checks are documented in [the test report](EXPERIMENTS.md).

```bash
python3 -m venv .venv
.venv/bin/python -m pip install 'jsonschema>=4.18,<5'
.venv/bin/python tools/check_api.py
```
