[English](API.md) · **简体中文**

# 公共 API v1

根路径为 [https://gswxy.com/api/genesis/](https://gswxy.com/api/genesis/world)。本地默认 `http://127.0.0.1:19541/api/genesis/`。追加下表路径即可。公共资源无需凭证，支持 GET 和 HEAD。没有公开的写操作或 WebSocket 控制接口。未特别标明时使用 UTF-8 JSON。不同请求可能来自相邻提交，请核对 `worldId`、`tick` 和地表采样步数。发现时间倒退或身份变化时拒绝拼接。

```bash
base=https://gswxy.com/api/genesis
curl -fsS "$base/world" > observation.json
curl -fsS --compressed "$base/terrain" > terrain.json
curl -fsS "$base/patch/32896" > patch.json
curl -fsS "$base/data.csv" > observations.csv
curl -fsS "$base/chain.ndjson?from=0" > first-page.ndjson
```

## 资源

`before` 为无符号排他上界，省略时返回最新一页。往前翻页将本页最小游标作为 `before`。`from` 为含端点的下界，查后续链接时取本页最大步加一。身份从 1 开始，位置从 0 开始。请用保留 64 位整数的解析器读取种子、符号串和计数，种子本身按十进制字符串传输。

| GET | 内容与游标 |
| --- | --- |
| `health` | 状态、身份、步数、正式标记、最近检查点、更新时间及双账差额。过期返回 503。 |
| `world` | 永久创世信息、当前摘要、档案目录、规则历史、分类器及项目链接。 |
| `frame?since=T` | 摘要及全部占用位置 `[身份,格号,长度,电量,相位]`。没有新步返回 204。 |
| `terrain?since=T` | 行优先字节层。高度、自由物质、流动介质、固定物质、痕迹及半电量上限 255。通常每四步更新，负载高时可到 16 步。相同步返回 204。 |
| `patch/I` | 以 I 为中心、边界裁剪的 17 × 17 格内精确场值、光照、结构、连接端点和相关在途包。 |
| `structure/ID` | 形成、首位来源、家族、深度、活动或终止记录、存在时的最后一次付费感知、前 128 个直接后代、最多 64 个祖先和最近 512 条痕迹。`refresh` 提示视图刚更新。 |
| `families` | 当前传递深度分布、最多 64 个最早仍有现存成员的家族与 64 个最近终止的家族。 |
| `family/ID?before=N` | 按结构身份倒序返回指定根家族的最多 128 个成员。 |
| `events?before=T` | 最近 128 个事件步内的记录，时间倒序。同一步内须保留原顺序用于核验。 |
| `replay/T` | 已记录的重要事件，含 `before`、`at`、`after` 以及事件时点地表。相邻帧可能为空，当前末端还没有下一帧。 |
| `trend?before=T` | 最多 128 条摘要，页内时间升序。 |
| `data.csv?before=T` | 最多 2,048 条摘要，按步升序，整数库存与毫秒，世界秒可含小数。 |
| `chain.ndjson?from=T` | 最多 512 条紧凑哈希链接，按步升序。 |
| `witnesses?before=N` | 按 `second.id` 倒序的最多 32 个候选，含地址和支出。 |
| `maintenance?before=N` | 按 `seq` 倒序的最近 128 条运维记录。 |
| `snapshots?before=T` · `snapshot/T` | 最多 128 条永久索引及 SHA-256，按索引下载二进制快照。短期本地存档不公开。 |
| `origin/FILE` | `world.json`、`rules.json`、`plan.json`、`beacon.json`、`initial.bin`、`terrain.csv`、`SHA256SUMS`。 |

## 字段约定

- `updatedMs`、`createdMs` 及 `realMs` 为 Unix 毫秒。`elapsedMs` 表示截至最近提交步的累计实算时长。`calendarMs` 含停机。`offlineMs=max(0,calendarMs−elapsedMs)` 会包含启动延迟和停止时未提交的零头，属于以提交步为边界的近似值，不能衡量每一次网络中断。`actualRate` 用实算时长，`calendarRate` 用日历时长。两者均以已执行的世界时长除以实测时间，创世时可为空。
- `structures` 为占用位置数，`totalStructures` 为累计身份数，`ledger.ended` 为终止数。相位 0、1、2、3 依次表示活动、低活动、休眠及已终止。`confirmedLife=0` 表示尚无经验证的生命。`census.unclassified` 与全部现存活动相位重叠。`period` 记录观察状态时段。`copies`、`chains` 和 `inherited` 为分类器累计计数。`chainStep` 与 `chain` 指最近的关键记录，可能落后于 `stateHash`。
- `pools` 给出 `ledger.stock.pool` 顺序。`residual` 依次为物质和能量差额。色彩、显示插值和材质阴影均不代表账面数值。痕迹动作 1 至 8 依次为休眠、复苏、移动采样、沉积、局部补充、损伤、发生变化的写入及脱离。移动仅在步数可被 16 整除时保留索引。缺失细节用命令行重放。

## 访问策略

204 无正文。分别处理参数错误 400、资源不存在或未记录 404、方法不允许 405、等待创世 425、限流 429、代理中断 502/504 和服务不可用 503。失败时展示最近有效快照的时间。不得补绘缺失的演化。仅在前台每 4 至 6 秒轮询帧，复用 `since`。地表请求宜至少间隔 30 秒，报错时退避。批量下载优先使用 GitHub 发布附件。

网关对汇总读取限制为每秒 48 次并允许短时突发。大文件类请求合计每秒 3 次、并发最多 6 路、单路每秒 1 MiB。服务的 HTTP 数据库读取并发最多为 4 路。可按可用性需求降低限额，不改变世界规律。与研究无关的数据和运维密钥不对外提供。

## 机器可读规范

[OpenAPI 3.1](openapi.json) 列出 18 条 GET 路径。在虚拟环境安装 jsonschema 4.18 以上版本后执行 `python3 tools/check_api.py --base https://gswxy.com/api/genesis/` 只读检查响应。没有结构记录时报告会列出不能实际检查的路径。此项验证接口兼容性，科学证据另用[创世与历史核验工具](VERIFICATION.zh-CN.md)。
