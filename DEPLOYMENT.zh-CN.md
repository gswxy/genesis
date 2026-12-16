[English](DEPLOYMENT.md) · **简体中文**

# 独立运行一个世界

网站公开唯一正式历史。本页命令在独立卷上建立明确标记的**本地**世界，不导入正式运行身份。已下载的公开档案可离线验证和重放。计算推进不需要模型、显卡、账号、遥测地址或网络服务。

## 在 Linux 上构建并运行

使用 64 位 Linux、Rust 稳定版（实测 Rust 1.100.1）、Cargo、C/C++ 工具链、make、Git 和 Python 3.11 以上版本。SQLite 随依赖构建。源码、原生构建和初始数据预留数 GiB。小规模测试可使用一至八个工作线程。正式部署使用八个工作线程、容器内存上限 2 GiB。根据[实测数据](BENCHMARKS.zh-CN.md)配置持久化容量。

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

打开[本地物质地图](http://127.0.0.1:19541/)。独立观察器内嵌于可执行文件，不需要远程素材。使用 Ctrl+C 停止，再用 `serve state` 继续。保留同一数据位置。仅对已停止实例或一致的恢复副本执行 `verify state`。`init` 的第三个参数仅为本地试验指定现实间隔。不得将初始化命令写入启动流程。

## 容器或系统服务

[Compose 示例](deploy/compose.yaml)挂载可执行文件与已初始化的本地数据，拒绝缺失路径，容器根文件系统只读。使用与目标镜像 glibc 兼容的构建环境。检查 `ldd target/release/genesis` 并在本地核验镜像摘要。启动容器前停止独立进程。以拥有该数据的非特权账号运行。

```bash
export GENESIS_UID="$(id -u)" GENESIS_GID="$(id -g)"
docker compose -f deploy/compose.yaml config --quiet
docker compose -f deploy/compose.yaml up -d --wait
curl -fsS http://127.0.0.1:19541/api/genesis/health
docker compose -f deploy/compose.yaml stop
```

也可按[系统服务示例](deploy/observer.service)建立对应服务账号，调整可执行文件和挂载位置，再将单元装入系统服务目录。不得让多个启动器分别运行同一历史的副本。默认只监听回环地址。保持计算端私有，仅通过 HTTPS 白名单开放[只读路径](docs/API.zh-CN.md)。观察接口不转发请求体、浏览器凭证、认证头或外部自带的运维请求头。

| 设置 | 行为 |
| --- | --- |
| `GENESIS_WORKERS` | 整数 1 至 16，默认 8。Rayon 工作线程与轻量 I/O 线程分离，遵守宿主更小的预算。 |
| `GENESIS_BIND` | 默认 `127.0.0.1:19541`。内置健康检查命令检查默认端口。 |
| `GENESIS_DISK_RESERVE_MIB` | 触发保护停止的剩余空间。默认 1,024 MiB，部署示例 2,048 MiB，正式策略为任一数据设备余量低于 40 GiB 时保护。 |
| `GENESIS_RSS_LIMIT_MIB` | 进程常驻内存安全线，默认 1,400 MiB，须低于容器硬限制。 |
| `GENESIS_RECEIPTS` | 初始化时可指定另一设备的空目录。一旦绑定，每次启动均需存在。 |
| `GENESIS_KEY_FILE` | 可选的本地运维密钥文件，仅服务账号可读。缺省禁用特权操作。不得提交或对外公开。 |
| `GENESIS_BACKUP_STATUS` | 异卷恢复验证成功后产生的只读回执。 |
| `GENESIS_PLAN_SHA256` · `GENESIS_ANCHOR` | 正式承诺绑定及独立位置目录。本地世界不设置。 |

## 正式实验运行原则

事先公开的[承诺](docs/VERIFICATION.zh-CN.md)绑定源码与未来信标。一次性创世指令验证固定哈希、时间、公钥及轮次签名，排他建立身份锚点并记录空初态。今后每次启动只校验和恢复，不接受新的种子、时钟或环境参数。合并代码或重新构建网站都不会部署新引擎。公开部署示例使用通用路径，不含基础设施密钥。

主站第四栏目展示同一份数据，沿用现有管理员登录。后台可查询运维状态、对已提交区间独立重放，以及立即生成一致快照。授权在服务器端检查。浏览器普通 Cookie 和查询参数均不承载引擎密钥。公开服务没有投放、加速、复活、调参、回档或选择初态的能力。后台也无法指定有利谱系。

可选的 [API 契约测试](tools/check_api.py)使用 Python jsonschema 4.x，只读公共资源。档案完整性需另行核验。服务器和界面验证见[测试报告](EXPERIMENTS.zh-CN.md)。

```bash
python3 -m venv .venv
.venv/bin/python -m pip install 'jsonschema>=4.18,<5'
.venv/bin/python tools/check_api.py
```
