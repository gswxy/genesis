[English](ARCHITECTURE.md) · **简体中文**

# 架构与不变量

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

只有唯一写入者执行步进。浏览、分类和独立见证都无法向解释器回写。系统时钟、内存限制、文件操作、凭证、网络和错误上报均处于状态转移函数之外。公开实验只有一个承诺。其他实例使用独立种子，标为本地世界。服务启动命令只能续算。

## 模块索引

| 源码 | 职责 |
| --- | --- |
| [lib.rs](src/lib.rs) | 整数场、按地址排序的稀疏结构、随机寻址、几何、库存及状态哈希。 |
| [dynamics.rs](src/dynamics.rs) | 每结构每步有限指令，Rayon 工作线程共享只读输入，信号寄存器不读取检测器。 |
| [settlement.rs](src/settlement.rs) | 确定顺序的仲裁、在途交付、外部输入、耗散、磨损、连接、回流、失败撤销及复核。 |
| [evidence.rs](src/evidence.rs) · [view.rs](src/view.rs) | 传递检测、付费感知、相位普查、重要事件判据、实时与地表投影。 |
| [manifest.rs](src/manifest.rs) · [beacon.rs](src/beacon.rs) | 创世承诺、固定 BLS 公钥、种子、UTC 与北京时钟、地形、档案完整性及独立初态重建。 |
| [persistence.rs](src/persistence.rs) · [runtime.rs](src/runtime.rs) | 独占锁、密封快照、检查点、重放到已提交位置、时间与分层保留。 |
| [chain.rs](src/chain.rs) · [archive.rs](src/archive.rs) · [receipts.rs](src/receipts.rs) | 版本化 SQLite 日志、事件证据、来源索引、关键状态哈希链和异卷逐步回执。 |
| [service.rs](src/service.rs) · [api.rs](src/api.rs) | 定时计算、受限只读接口、资源保护与鉴权运维检查。 |
| [main.rs](src/main.rs) · [cli.rs](src/cli.rs) · [controls.rs](src/controls.rs) · [windows.rs](src/windows.rs) · [bench.rs](src/bench.rs) | 离线试验、重放、解释复核、成本度量与显式初始化。 |
| [observer.html](examples/observer.html) · [tools](tools) | 独立浏览器观察器、独立 Python 验证器、测试、核查及发布工具。 |

## 复现边界

- 核心使用整数运算，发行构建开启溢出检查。寻址混合器及测试排列有意使用模乘。记忆与耦合采用限幅。磨损、位置、身份及余额均有边界。时钟和存储计数在表示上限前停止。16 个符号槽、四个正交方向、单格最多一个结构及有限输入共同约束可能空间，没有另设种群目标。
- 核心摘要为规则标识的 ASCII 字节串接 Core 的 bincode 1 序列化结果后计算 SHA-256。使用有序映射和确定的竞争请求裁决。单份快照没有身份签名。格式依次为 `LATTICE` 和字节 1、未压缩内容的 32 字节 SHA-256、包含规则名、分类器名、核心与检测器的 Zstandard 数据流。重新压缩可改变文件字节。加载器的解压上限为 256 MiB。先用独立来源的文件摘要核验。
- 可以从检查点重新计算活动观测。内存中有限的解释数据不能代替完整日志。在执行语义验证一致的范围内，可通过确定性重放重建原始感知、动作和轨迹细节。现实时间、宿主负载、访问方式、材质着色、倍率显示、浮点计时不计入核心哈希。库存须逐个整数精确相符。时长比较采用分布统计，不对状态哈希使用近似容差。
- 161 步测试同时覆盖不同遍历次序、1、8 和 16 个工作线程、关闭分类器，以及有连接和在途包时的恢复，核心结果相同。两台 x86-64 机器在 8,192 步也相符。尚未证明所有架构、编译器、操作系统、序列化版本和未来优化均逐位等价。出现差异时保留两份快照、构建标识及最早分歧步。

## 运行与存储

写入者在同一 SQLite 事务中提交时间位置、状态和观察器摘要、谱系、采样、重要事件窗口及哈希链接。存档步先同步并验证文件，再提交索引。异卷回执和外部位置标记在主事务后更新。崩溃可能使主库领先一步。更大差距、回执超前、创世档案异常、挂载错误、必需卷缺失或标记冲突均阻断启动。详见[恢复说明](RECOVERY.zh-CN.md)。

当步进耗时超过目标间隔的 70% 时，观察帧降至每四步发布一次，地表缓存也相应延长。若未赶上下一步时间，从已完成步重新计时，不补算。资源逼近安全阈值时存档并停机。宿主耗时不折算为模拟能量，也不作为淘汰结构的依据。
