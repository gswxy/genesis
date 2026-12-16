[English](VERIFICATION.md) · **简体中文**

# 独立核验创世与历史

## 公开承诺

公开承诺只有一个。在指定轮次前，核对[公开仓库](https://github.com/gswxy/genesis/tree/main/publication)的 `publication/plan.json` 与 [GitHub 发布页](https://github.com/gswxy/genesis/releases)带时间戳的承诺附件。保留文件和 SHA-256，比较**托管服务记录的发布时间**与 `scheduledUtc`。文件或 Git 提交自报的时间无法单独证明提前公开。测试种子和其他实例的初态均不能用作备选。中继暂时不可用时仍使用已指定的同一轮次。

承诺固定发布版本、源码提交、原始未压缩 tar 哈希、规则、配置、指纹、[drand quicknet](https://api.drand.sh/v2/beacons/quicknet/info) 信标链及 BLS 公钥、唯一未来轮次 R 和以下派生算法。轮次 Unix 秒为 `1692803367 + 3*(R−1)`。生成承诺时要求距指定轮次超过 90 秒。规范字节使用 Rust serde_json 的缩进输出，末尾不加换行。

1. 解码 48 字节签名。Rust 验证器使用[源文件](../src/beacon.rs)中的域分隔符和固定群公钥，验证 G1 签名，消息为 64 位无符号大端轮次的 SHA-256。回归向量取第 30,000,000 轮。公开中继提供签名字节，替代签名仍须通过群验证。
2. 依次拼接 ASCII `GENESIS/v1/quicknet`、一个零字节、八字节大端轮次和解码后签名的 SHA-256。计算拼接结果的 SHA-256，前八字节按无符号大端整数读取，直接使用完整 64 位结果，不检查生成世界是否理想。
3. 依据[规则](RULES.zh-CN.md)重建地形、物质、光照和空初态。对 UTF-8 文本 `GENESIS/1/{createdMs}/{planSha256}/{initialHash}` 求 SHA-256，取小写十六进制表示的前 32 个字符作为世界 ID。种子和规则重现初态，档案身份另绑定时间和承诺。

## 核验档案

从[稳定发布页](https://github.com/gswxy/genesis/releases/tag/v1.0.0)取得下面两个压缩包及校验清单。在可信的标签源码目录运行。从正式发布后的主分支独立获取 `publication/world.json`。冻结标签早于信标，无法预先包含后续结果。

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

用网站获取第二份副本时只下载列出的文件。再与之前取得的清单比较，或在 Python 检查时附加 `--expected publication/world.json`。脚本仅用 Python 标准库独立重建每个格子、未压缩初态正文摘要与核心哈希。`--bin` 额外调用可信程序检查 BLS 和完整解码的快照。省略这个参数时，派生结果相符**不能鉴别信标签名**。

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

`sourceSha256` 覆盖约定前缀及 pax 头中提交信息所对应的完整未压缩 Git tar。GitHub 自动生成的源码包可能有不同封装或前缀。规则指纹依次对以下文件进行摘要，每份正文之前写入八字节大端字节长度。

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

规则指纹覆盖范围小于源码包，用于辨别物理变化，应同时检查两个摘要。Git 版本导致封装差异时，以发布的未压缩 tar 为准。二进制摘要标识一次特定构建，编译器和链接环境可能影响文件字节。

## 核验一段历史

第零步、每 64 步及其他关键事件均形成链接。[载荷](../src/chain.rs)包含前一链接、核心哈希、世界身份、步数、模拟毫秒、现实 Unix 毫秒、累计运行时长、规则和指纹、有序事件名、事件摘要、物质与能量及结构数量。SHA-256 覆盖按字段顺序紧凑编码的 UTF-8 JSON。事件正文使用键排序的紧凑 JSON，保持数组顺序。首次前序摘要为 64 个零。[Python 验证器](../tools/verify_chain.py)同时核对事件内容、时间、常规锚点覆盖和 CSV 收支。

```bash
python3 tools/verify_chain.py origin/world.json first-observation \
  --capture https://gswxy.com/api/genesis/ --bin "$g"
"$g" check-chain origin first-observation/chain.ndjson
python3 tools/verify_chain.py origin/world.json next-observation \
  --capture https://gswxy.com/api/genesis/ --prior first-observation/tip.json --bin "$g"
```

单次采集最多 2,048 条链接。再次使用 `--prior` 可续取下一段。还没有新的关键记录时不会创建新目录。[月度证据发布页](https://github.com/gswxy/genesis/releases)汇集由独立见证工作流验证的分段档案。[索引](https://github.com/gswxy/genesis/blob/observations/evidence/latest.json)提供外部末端摘要、附件 SHA-256 和前序引用。请独立保存。对解压后的后续段，使用 `--prior` 提供可信的前序末端，使用 `--expected` 加入已记录的本段末端链接哈希。首段从第零步开始。

物理复现按两个已公布步数之差执行。用可信终点核对核心哈希，如果同时拥有两个文件还可比较观察器状态。用 `review` 复核相距 1 至 16,384 步的一对快照间的局部传递。更长历史可从此前的永久检查点开始。若提示首段缺失，请改用更早的检查点。不能将未来推演当作已观察事件的证据。

**信任边界。** 哈希链可以借助已保留的证据发现变更。仅靠它不能证明从未停机、排除特权干预、确定现实钟准确或防止全部副本同时被改写。常规锚点之间的事件、未提交数据和运维记录需要额外证据。仓库和网站属于同一管理者。第三方独立保留摘要及重放状态，可以提供更强的外部复核。
