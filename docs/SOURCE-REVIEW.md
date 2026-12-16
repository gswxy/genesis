[English](SOURCE-REVIEW.en.md) · **简体中文**

# 三个参考实现的核查

核查采用固定的 Git 提交，读取源文件和测试条件。下列数值仅描述上游条件。没有移植第三方源代码、数据、模型或素材，项目依赖许可另见 [NOTICE](../NOTICE.md)。

## Vivere

[9d76cbcc42e347ff3cb0cf34c19ecfe7cff11b27 的 MIT 许可](https://github.com/skelinn/vivere/blob/9d76cbcc42e347ff3cb0cf34c19ecfe7cff11b27/LICENSE) 归 Vivere contributors。检查了 [energy.rs](https://github.com/skelinn/vivere/blob/9d76cbcc42e347ff3cb0cf34c19ecfe7cff11b27/crates/vivere-core/src/energy.rs)、[world.rs 第 194 行以后的初始化及步进与第 821 行以后的复核和快照](https://github.com/skelinn/vivere/blob/9d76cbcc42e347ff3cb0cf34c19ecfe7cff11b27/crates/vivere-core/src/world.rs#L194)、[config.rs](https://github.com/skelinn/vivere/blob/9d76cbcc42e347ff3cb0cf34c19ecfe7cff11b27/crates/vivere-core/src/config.rs)、organism.rs、brain.rs、grid.rs、metrics.rs 及 [sim.rs](https://github.com/skelinn/vivere/blob/9d76cbcc42e347ff3cb0cf34c19ecfe7cff11b27/crates/vivere-core/tests/sim.rs)。上游默认提供 250 个起始个体。测试检查 4,000 步浮点能量误差、恢复后续算及测量对轨迹的影响。可借鉴光场差异、遗留物暂存与耗散、运动和连接成本、快照重放。这里需要另立物质总账，区分吸收和照射，不沿用创始种群、食物生成或生态干预。

## ALIEN

[68a540bb0e4a6030a5187b931a91bcda344c3aac 的 BSD-3-Clause 许可](https://github.com/chrxh/alien/blob/68a540bb0e4a6030a5187b931a91bcda344c3aac/LICENSE) 归 Christian Heinemann。以 [source/Engine/Impl/Kernels](https://github.com/chrxh/alien/tree/68a540bb0e4a6030a5187b931a91bcda344c3aac/source/Engine/Impl/Kernels) 为根，检查 ObjectConnectionProcessor.cuh 第 130–269 行的增删阶段与双端连接、MuscleProcessor.cuh 第 181–212 行的信号和几何角度耦合、EnergyProcessor.cuh 第 289–327 行的吸收转账、NeuronProcessor.cuh 的输入汇合与限幅。对照 [EnergyFlowTests.cpp](https://github.com/chrxh/alien/blob/68a540bb0e4a6030a5187b931a91bcda344c3aac/source/Engine/Impl/Tests/EnergyFlowTests.cpp)、MuscleTests.cpp 和 ConnectionMutationTests.cpp 的预置连接、能量梯度和分支场景。借鉴局部连通、带代价传递和分阶段处理争用。CUDA 内核、预制细胞职业和连续粒子运动不属于本项目的运行依赖。

## cuBFF

[f212e849027c98fcf4b242eccfb5fed435223e23 的 Apache-2.0 许可](https://github.com/paradigms-of-intelligence/cubff/blob/f212e849027c98fcf4b242eccfb5fed435223e23/LICENSE) 与 [论文](https://arxiv.org/abs/2406.19108)。检查 [common_language.h](https://github.com/paradigms-of-intelligence/cubff/blob/f212e849027c98fcf4b242eccfb5fed435223e23/common_language.h#L204)、common.h、bff.inc.h、bff.cu、[main.cc](https://github.com/paradigms-of-intelligence/cubff/blob/f212e849027c98fcf4b242eccfb5fed435223e23/main.cc#L177)、python/find_selfrep_parents.py、python/selfrep_spawning.py、test.sh。该提交常规程序带长 64，成对计算最多执行 8,192 步，默认程序数 131,072、变异参数 1/4,096。CheckSelfRep 用 13 个噪声邻居和 4 次追加传代做候选评分。回归脚本固定 256 轮和种子 10248。以上是实现条件，不能外推论文结论。借鉴受限写入、独立续写与对照验证。这里采用固定邻接、有限物质与局部付费，不使用整段内存复制、全域洗牌或从上游迁入的程序。图案相同不构成来源证明，复制也不推出生命或智能。
