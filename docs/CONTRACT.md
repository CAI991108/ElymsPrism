# 内容束契约 v3

> 状态：**v3，2026-11-12**。v3 相对 v2 的**唯一**改动：`meta.json` 增加必有字段 `transparency`（透明口径）。帧字节、摘要算法、索引字段都没变 —— 见 §7。
> 机器可读版：[schema/bundle.schema.json](../schema/bundle.schema.json)。检查器：[tools/check_bundle.py](../tools/check_bundle.py)。
> 历史：v1 只活了一天（未发布、无外部消费者）；v2 的改动是 `public` 三态；v3 的改动是透明。决定记录：[ADR-0002](adr/0002-contract-v3-transparency.md)。

## 0. 为什么只有这一份

同一份格式同时服务三条边界：

| 边界 | 用它的哪一部分 |
| --- | --- |
| Windows → Arch | 整个内容束（跨机同步） |
| 内容 → 引擎 | 整个内容束 |
| 终端 ↔ 浏览器 | 同一条帧流，只是 transport 不同 |

**唯一的契约应该只有一个版本号。** 多一个格式就多一处漂移。

## 1. 目录形状

```
bundle/
  bundle.json                 # 索引 + 整束摘要
  units/<slug>/meta.json      # 单元元数据（权威）
  units/<slug>/frames/0001.ppm
  units/<slug>/frames/0002.ppm
  ...
```

- `<slug>`：`[a-z0-9][a-z0-9-]*`，长度 1–64。
- 帧文件从 `0001` 起连续编号，四位补零，扩展名固定 `.ppm`。
- 不允许嵌套更深、不允许额外文件（夹具与测试文件放别处）。
- `bundle.version` 与每个 `meta.version` 必须**完全相同**。

## 2. bundle.json

| 字段 | 类型 | 必有 | 含义 |
| --- | --- | --- | --- |
| version | string，`"MAJOR.MINOR"` | 是 | 契约版本；引擎只认 major |
| generated_at | string，RFC3339 | 是 | 生成时间 |
| generated_by | string | 是 | 生成者（工具名 + 版本） |
| source_repo | string，URL | 是 | 上游仓库地址 |
| source_commit | string 或 null | 是 | 上游提交；未知就写 null，**不要瞎填** |
| units | array，≥1 | 是 | 单元索引 |
| sha256 | string，64 位小写十六进制 | 是 | 整束摘要（见 §5） |

**单元索引**（`units[]` 的每一项）：

| 字段 | 类型 | 必有 | 含义 |
| --- | --- | --- | --- |
| slug | string | 是 | 与目录名一致 |
| sha256 | string，64 hex | 是 | 单元摘要（见 §5） |
| grid | object `{cols, rows}`，正整数 | 是 | 字符格尺寸 |
| fps | number > 0 | 是 | 采样帧率（**不是**播放帧率；播放由引擎决定） |
| frames | integer > 0 | 是 | 帧数 |
| public | `true` / `false` / `null` | 是 | 三态：可公开 / 明确不可公开 / **未判定**。`null` 不是 `false` |
| license | string | 是 | 许可标识（如 `self-made`、`CC0`、`unlicensed`） |

**索引不带透明**：透明是像素数据的属性，属于 `meta.json`（§3.1），不是筛选/发布决策。

## 3. units/<slug>/meta.json

| 字段 | 类型 | 必有 | 含义 |
| --- | --- | --- | --- |
| version | string，`"MAJOR.MINOR"` | 是 | 必须与 `bundle.version` 完全相同 |
| slug | string | 是 | 必须等于目录名 |
| kind | `"pixel-frames+ppm-p6"` | 是 | 本版只有这一种 |
| grid | `{cols, rows}` | 是 | 必须与索引一致 |
| fps | number > 0 | 是 | 必须与索引一致 |
| frames | integer > 0 | 是 | 必须与索引一致 |
| frame_pattern | string | 是 | 本版固定 `frames/%04d.ppm` |
| pixel_format | object | 是 | 见 §4 |
| public | `true` / `false` / `null` | 是 | 必须与索引一致 |
| license | string | 是 | 必须与索引一致 |
| source | object | 是 | `{repo, note}`，人读的来源说明 |
| transparency | object | 是 | **v3 新增**，见 §3.1 |
| sha256 | string，64 hex | 是 | 必须与索引一致 |

**索引与 meta 的重复是故意的**：索引给「不读帧就能决策」的用途（列出、筛选、拒绝），meta 给「渲染时」的用途。两者不一致 → 直接失败，不猜哪个对。

### 3.1 transparency（v3 新增，必有）

两种形态，**键集必须精确吻合**：

```json
{ "mode": "none" }
{ "mode": "key", "color": "#FF00FF" }
```

- `mode`：`"none"`（没有透明像素）或 `"key"`（键色透明）。
- `color`：仅 `mode: "key"` 时有；大写 `#[0-9A-F]{6}`。
- 匹配是**精确相等**：没有容差、没有 fuzz、不做 alpha 混合、不猜近似色。
  要软边就在生成端先阈值化；真正的 alpha 通道留给以后的 major。
- 没有「省略即无透明」：v3 必须显式声明。省略 → 报错。
- v2 的 meta **不得**出现 `transparency`（未知字段 → 报错）。

## 4. 像素格式

- 编码：**PPM P6**（二进制，无损，标准库可解析）。
- `maxval` 固定 **255**。
- `width` 必须等于 `grid.cols`；`height` 必须等于 `grid.rows × 2`。
- **一个字符格 = 1 列 × 2 像素（上、下）** —— 正好对应半块字符 U+2580 的前景/背景。
- 每帧字节数必须恰好是 `width × height × 3`（RGB，**不含 alpha 通道**）。

本版不带：alpha 通道、调色板、音频、时序曲线、图层。

## 4.1 透明的表面语义（规范）

内容只负责**声明**哪些像素透明；**怎么画**是表面适配器的事。以下规则对所有表面强制：

**L1（ANSI 半块 + 真彩）**，一格里上下两个像素：

| 上半 | 下半 | 输出字形 | 前景 | 背景 |
| --- | --- | --- | --- | --- |
| 透明 | 透明 | 空格 | 不发光 | **终端默认背景（SGR 49）** |
| 透明 | 不透明 | `▄` U+2584 | 下半颜色 | **终端默认背景（SGR 49）** |
| 不透明 | 透明 | `▀` U+2580 | 上半颜色 | **终端默认背景（SGR 49）** |
| 不透明 | 不透明 | `▀` U+2580 | 上半颜色 | 下半颜色 |

- 透明像素的 RGB **不得**输出；键色**不得**上屏。
- 透明半边的背景必须是终端默认背景（`SGR 49`）：终端自己的主题和 alpha 决定它长什么样。引擎**不得**猜、也不得注入某个「背景色」。
- 脏格比较必须包含透明状态：一格从实色变透明（或反过来）必须重画。
- 整格透明时不要发前景色（避免终端把默认前景涂在空格上）。

**L2（sixel / kitty graphics）**：透明像素 → `alpha = 0`；其余 → `alpha = 255`（硬边）。不做边缘融合。

**L3 / L4** 同理：透明像素在任何表面都不能变成某个具体颜色。

## 5. 摘要算法

**规范序列**，逐字节可复现：

```
# 单元摘要
digest = ""
for name in sorted(帧文件名):
    digest += "{name} {sha256hex(帧文件字节)}\n"
unit.sha256 = sha256(digest.encode("utf-8"))

# 整束摘要
digest = ""
for slug in sorted(单元 slug):
    digest += "{slug} {unit.sha256}\n"
bundle.sha256 = sha256(digest.encode("utf-8"))
```

注意：每行末尾都有换行符（含最后一行）。排序按字节序。文件名用相对名（`0001.ppm`），不带路径。

**透明不改变摘要**：键色像素照常参与哈希；`transparency` 只是元数据。

## 6. 严格性规则

1. **未知字段一律报错**，不忽略、不猜测。
2. **未知 major 一律拒绝**，错误信息里要写明「需要哪一版」。
3. **类型不对就报错**（`frames: 3.0` 不接受，要整数）。
4. **索引与 meta 不一致就报错**，不自动修复。
5. **坏的 bundle 永不覆写**：生成端拒绝写，引擎端拒绝读。
6. 解析失败时**不要**回退到「尽力而为」——契约要么成立，要么不存在。
7. `bundle.version` 与每个 `meta.version` 不一致 → 错。
8. v3 的 meta 缺 `transparency` → 错；v2 的 meta 出现 `transparency` → 错。
9. `transparency.mode` 与键集不吻合、`color` 不是大写 6 位 hex → 错。

## 7. 版本与迁移

- `3.x` **只允许澄清与工具改动**。任何字段的增删改 → **升 major**。
- v1 → v2：`public` 从 boolean 变成 `true` / `false` / `null` 三态（major）。
- **v2 → v3：`meta.json` 增加必有 `transparency`（major）。** 帧字节与摘要算法不变，所以单元/整束摘要**不变**；生成端只需改 meta 与两处 `version`。
- **支持窗口**：引擎与检查器同时接受 major **2 和 3**。v2 视为「没有透明」，v3 必须声明。上游全部迁到 v3 之后，引擎可以只留 3（那是下一次 major 的事）。
- 迁移顺序：**协议先于实现** —— 文档 + schema + 检查器 + 夹具 → 引擎实现 → 生成端重出 meta。
- 引擎在 `docs/UPSTREAM.md` 里声明支持的 major 列表。

## 8. 什么不该进内容束

- 任何编解码流（mp4 / webm / gif）。
- 绝对路径、本机用户名、密钥。
- `public` 不是 `true` 的素材进发布物 —— 引擎的发布路径必须能**拒绝**，不是靠人记得。

## 8.1 public 的三态

| 值 | 意思 | 发布路径 |
| --- | --- | --- |
| `true` | 明确可公开 | 放行 |
| `false` | 明确不可公开 | **拒绝** |
| `null` | **未判定**（口径没定） | **拒绝** |
