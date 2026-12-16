[English](README.md) · **简体中文**

# GENESIS · 衍生

**当每一次复制都必须消耗身边的物质时，结构能否延续？**

GENESIS 是一项长期公开运行的人工生命实验。服务器从没有生命、绑定指令、遗传策略或既有经验的初态，持续推进唯一的数字世界。光照、迁移、结合、磨损和竞争在局部发生，即使无人注视，世界依然变化。浏览器可以从不同尺度观察同一条历史。

[观察星球](https://gswxy.com/genesis) · [当前数据](https://gswxy.com/api/genesis/world) · [发布档案](https://github.com/gswxy/genesis/releases) · [独立验证](docs/VERIFICATION.zh-CN.md)

> **自然起源尚未验证。** 这里的结构是模型中的物理记录。经核验的连续传递可以说明信息如何复制。仅凭复制无法断定生命、智能或意识已经出现。

## 研究问题

数字演化实验可以从现成复制者开始，也可以从允许复制者形成的底层环境开始。GENESIS 研究后一种情形。片段能否自行组合、负担维持成本、分离后继续传递差异，或在行动时利用以往输入的痕迹？地理差异、独立起源、共同来源和检测偏差各能解释多少现象？[研究设计](RESEARCH.zh-CN.md)列出替代解释与检验方式。

实验没有成功期限、适应度排行榜、目标种群数或预定的智能形态。停滞、丧失能力、休眠与沉寂都属于允许的结果。运行者不投放祖先、不替换身份、不筛选种子，也不会为改善结果而重开世界。修改已发布的物理、遗传、资源或时间规律，须另行明确授权并公开记录。

## 世界如何运行

| 属性 | v1.0.0 冻结设计 |
| --- | --- |
| 空间 | 256 × 256 个有限格点，四向局部接触。球面为可视化投影，接缝和极点不增加邻居。 |
| 时间 | 每个已提交步代表 337.5 个世界秒，256 步为一昼夜。目标现实间隔 11.25 秒，名义倍率 30 倍。停机不补步。 |
| 资源 | 封闭的整数物质总账。实际吸收的阳光提供能量，耗散热离开可用边界。储存及在途的每份资源都有唯一归属。 |
| 结构 | 每个占用格点含 1 至 16 个四位符号。局部状态决定连接、储存、感知、磨损、运动和付费反应。 |
| 遗传 | 物质逐个符号结合。写入可能引入比特变化。增加、丢失、重复、终止与断连可影响后续行动。新结构的私有寄存器从空白开始。 |
| 证据 | `chain-1` 分类器追踪地址、写入顺序、资源扣除、分离与第二次完整传递。观察标签不赋予任何能力或资源。 |

每步结算后，程序检查 `物质总量 = 初始物质总量` 及 `可用能量 = 初始能量 + 吸收光能 − 耗散热`。每 64 步及快照核验时独立全量复核。出现差异时保留证据并停止推进。详见[精确规则与成本](docs/RULES.zh-CN.md)、[配置](config/rules.json)和[技术架构](ARCHITECTURE.zh-CN.md)。

Rust 核心并行读取不可变状态，按稳定顺序解决争用。独立观察器将证据与当前步游标写入同一 SQLite 事务。Zstandard 快照、独立位置保护和异卷提交回执用于恢复。Axum 提供只读数据。独立[观察器](examples/observer.html)不需要远程素材。模拟无需访客、语言模型、GPU 或外部推理接口。

## 本地运行

使用 64 位 Linux、Rust 稳定版和 Cargo、C/C++ 编译器、make。可选工具使用 Python 3.11 及以上版本。参考构建使用 Rust 1.100.1。试运行建议两个 CPU 工作线程，为运行时预留 2 GiB 内存，并为构建与初始数据预留数 GiB 空间。持久化存储会随历史增长，长期运行前请参阅[容量与基准](BENCHMARKS.zh-CN.md)。

```bash
git clone https://github.com/gswxy/genesis.git
cd genesis
git checkout --detach v1.0.0
cargo build --release --locked
g=target/release/genesis
"$g" init state 2026
GENESIS_WORKERS=2 "$g" serve state
```

打开[本地观察器](http://127.0.0.1:19541/)。按 Ctrl+C 结束服务。下一次执行 `serve state` 即可继续。初始化只进行一次。[部署说明](DEPLOYMENT.zh-CN.md)包括 Compose、Linux 服务及资源设置。[恢复手册](RECOVERY.zh-CN.md)涵盖分层备份、故障证据、安全还原和硬件迁移。

## 创世与公开数据

**已创世** · 2026-12-16T14:46:40.108+08:00（北京时间） · [唯一正式世界](publication/world.json) `553698bf4336f19a3e60387df962f60a`。第 34866742 轮，种子 `6869874312799903830`，初始物质 7,768,466，可用能量 12,582,912。初始结构与生命均为零。

源码标签先于抽签冻结。[创世公开目录](https://github.com/gswxy/genesis/tree/main/publication)在公告后保存计划，创世后保存身份。创世前数据接口返回 425。[稳定版](https://github.com/gswxy/genesis/releases/tag/v1.0.0)收录精确源码、初始地形、能量分布、带签名的随机源、快照、验证工具和试验资料。[创世清单](https://gswxy.com/api/genesis/origin/world.json)记录永久世界 ID、UTC 和北京时间、版本、源代码校验值、规则、随机算法、种子及初始总账。创世前的所有记录均与正式历史隔离。

公告锁定未来唯一一轮 drand quicknet 随机信标。对固定域标记、轮号及签名摘要进行 SHA-256 运算，得到一个 64 位种子。创世后世界无需依赖信标。[核验说明](docs/VERIFICATION.zh-CN.md)列出如何核验独立发布时间、BLS 证明、源码归档、初态与连续历史记录。SHA-256 链可用于与外部留存记录比对，无法单独证明运行者从未干预。

| 资源 | 内容 |
| --- | --- |
| [JSON](https://gswxy.com/api/genesis/world) · [CSV](https://gswxy.com/api/genesis/data.csv) | 身份、最新收支、活动、实际时间与历史采样。 |
| [事件](https://gswxy.com/api/genesis/events) · [维护](https://gswxy.com/api/genesis/maintenance) | 带时间的观测、候选与操作记录。 |
| [哈希链](https://gswxy.com/api/genesis/chain.ndjson?from=0) · [快照](https://gswxy.com/api/genesis/snapshots) | 创世起的公开记录和永久二进制检查点。 |
| [API](docs/API.zh-CN.md) · [OpenAPI](docs/openapi.json) | 读取限额、单位、分页游标与机器可读规范。 |

## 复现结果

进行简短的独立验证前，停止本地观察服务。以下命令采用不同调度回放**本地种子**的前 128 步。输出写入独立文件，服务进度不会改变。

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

复核正式历史时，下载单独发布的 `origin-v1.0.0.tar.gz`、`genesis-v1.0.0.tar.gz` 和 `SHA256SUMS`。按[档案核验流程](docs/VERIFICATION.zh-CN.md)检查后，将解压出的 `origin` 目录传给 `replay`。步数采用两个已记录时点之差。将结果状态哈希与独立留存的记录比较。公开的[复核示例](EXPERIMENTS.zh-CN.md)同时提供起止快照，以便检验因果。

## 结果与局限

| 证据 | 已检验的内容 |
| --- | --- |
| **A · 工程** | 15 项 Rust 测试、28 项黑盒检查、48 组服务器负载、异卷恢复、隔离权限及浏览器验证。 |
| **B · 受控延续** | 32 次已知序列试验均检出连续传递。更严格地限定起始来源后，31 次试验保留 115 个窗口，其中四次试验出现七个延续差异。断路与空白对照均为零。 |
| **C · 隔离无预植** | 初版六次试验没有对外写入。修订版 12 次试验中复核了 660 个连续传递窗口，33 个保留差异。窗口存在重叠。其中六次试验使用留出输入。 |
| **C · 正式世界** | 隔离试验结果不计入正式历史。在线分类需独立复核，复核前只标为候选。详见[项目状态](PROJECT_STATUS.zh-CN.md)。 |

[完整报告](EXPERIMENTS.zh-CN.md)列出断路与打乱对照、排除项、未通过复核的记录和原始输入。受控配对检验中，既往输入通过个体私有记忆，在末次输入相同时改变了行动。有益学习、开放式复杂化、演化出的神经网络与认知仍未得到验证。若要主张生命已经出现，仍需有关边界保持、自我维持、更新、独立繁衍和跨代遗传差异实际后果的证据。

有限符号表、16 符号上限、二维格点与狭窄的检测判据都会影响结果。整数状态转移已在两台 x86-64 系统和多种线程数下比较。其他硬件、编译器版本和并行方式仍需实测。运行时间、渲染、压缩字节及浮点摘要应与精确核心哈希分开核验。项目尚无多年运行实绩。

## 研究来源、贡献与引用

本项目独立实现。[源代码核查](docs/SOURCE-REVIEW.md)比较 [Vivere](https://github.com/skelinn/vivere)、[ALIEN](https://github.com/chrxh/alien)、[cuBFF](https://github.com/paradigms-of-intelligence/cubff) 及[相关自复制研究](https://arxiv.org/abs/2406.19108)，记录具体提交、许可、借鉴思路与比较局限。第三方代码见[依赖清单](docs/DEPENDENCIES.md)。

请阅读[贡献指南](CONTRIBUTING.zh-CN.md)、[安全说明](SECURITY.zh-CN.md)、[后续计划](ROADMAP.zh-CN.md)和[变更记录](CHANGELOG.zh-CN.md)。引用本项目时使用 [CITATION.cff](CITATION.cff)，同时注明源码提交、规则和检测器版本、世界 ID、步数范围、证据摘要及访问日期。

GENESIS contributors (2026). *GENESIS · 衍生. An open artificial life experiment on finite digital matter* (v1.0.0). [软件与证据](https://github.com/gswxy/genesis/releases/tag/v1.0.0)。

[Apache-2.0](LICENSE) · [声明与适用范围](NOTICE.md)
