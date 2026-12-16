[English](CONTRIBUTING.md) · **简体中文**

# 参与 GENESIS

欢迎中英文复核报告、反例、缺陷报告、性能分析和文档修订。可通过 [Issue](https://github.com/gswxy/genesis/issues) 描述问题，通过 Pull Request 提交可审查的修改。安全问题请[私下报告](SECURITY.zh-CN.md)。

## 贡献的边界

合并只影响开发分支。唯一公开实验有单独核定的程序、版本、规则指纹和部署流程。贡献者无法向正式服务部署程序。独立世界须使用自己的身份，清晰区分于正式历史。修改及干预只能在隔离副本中执行。

- 对于观测，请给出世界 ID、标签、分类器、起止步数、证据来源、校验值和完整命令。列出零结果、缺失前段、反例和混杂因素。将直接观测与事后分析分开。
- 对于行为结论，请说明可证伪判据、适当对照、重复实验单位、输入预算和选择偏差处理方式。新试验开始前登记修订。避免由单一计数推出认知能力。
- 对于修改，请说明对物理、确定性调度、持久化、迁移、公开数据和既有结果的影响。添加回归测试并同步更新双语文档。将重构与规则变更分开。不得提交任何凭证、本地数据、主站代码或无关资源。

## 审查之前

```bash
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --release --locked
cargo build --release --locked
python3 tools/notices.py | diff -u docs/DEPENDENCIES.md -
python3 tools/recovery.py
python3 tools/smoke.py
python3 tools/results.py
```

Git 提交标题使用英文。尽可能离线测试。修改计算行为时，补充相关[试验](EXPERIMENTS.zh-CN.md)或[基准](BENCHMARKS.zh-CN.md)。更正结果时保留原协议和证据。所有提案均需通过测试和人工审查后方能接纳。不得自动升级正式规则。贡献按 [Apache-2.0](LICENSE) 提交，并附兼容的第三方声明。
