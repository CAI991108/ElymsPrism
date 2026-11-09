# 内容束契约 v2

> 状态：**v2，2026-11-10**（v1 只活了一天，未发布、无外部消费者；改 `public` 的类型必须升 major —— 见 §7）。这份文档是上游（Project Elyms）与本仓之间**唯一**的接口。
> 机器可读版：[schema/bundle.schema.json](../schema/bundle.schema.json)。检查器：[tools/check_bundle.py](../tools/check_bundle.py)。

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

## 2. bundle.json

| 字段 | 类型 | 必有 | 含义 |
| --- | --- | --- | --- |
| version | string，`"2.x"` | 是 | 契约版本；引擎只认 major |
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

## 3. units/<slug>/meta.json

| 字段 | 类型 | 必有 | 含义 |
| --- | --- | --- | --- |
| version | string，`"2.x"` | 是 | 同契约版本 |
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
| sha256 | string，64 hex | 是 | 必须与索引一致 |

**索引与 meta 的重复是故意的**：索引给「不读帧就能决策」的用途（列出、筛选、拒绝），meta 给「渲染时」的用途。两者不一致 → 直接失败，不猜哪个对。

## 4. 像素格式

- 编码：**PPM P6**（二进制，无损，标准库可解析）。
- `maxval` 固定 **255**。
- `width` 必须等于 `grid.cols`；`height` 必须等于 `grid.rows × 2`。
- **一个字符格 = 1 列 × 2 像素（上、下）** —— 正好对应半块字符 U+2580 的前景/背景。
- 每帧字节数必须恰好是 `width × height × 3`（RGB，无 alpha）。

本版不带：alpha、调色板、音频、时序曲线、图层。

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

## 6. 严格性规则

1. **未知字段一律报错**，不忽略、不猜测。
2. **未知 major 一律拒绝**，错误信息里要写明「需要哪一版」。
3. **类型不对就报错**（`frames: 3.0` 不接受，要整数）。
4. **索引与 meta 不一致就报错**，不自动修复。
5. **坏的 bundle 永不覆写**：生成端拒绝写，引擎端拒绝读。
6. 解析失败时**不要**回退到「尽力而为」——契约要么成立，要么不存在。

## 7. 版本与迁移

- `2.x` **只允许澄清与工具改动**。任何字段的增删改 → **升 major**。
- v1 → v2 的唯一改动：`public` 从 boolean 变成 `true` / `false` / `null` 三态。按上一条规则，这算 major（不是「加个可选字段」）。
- 宁可升版本，也不要偷偷加字段：严格解析意味着「加一个字段」就是破坏性变更。
- 引擎在 `docs/UPSTREAM.md` 里声明支持的 major 列表。
- 迁移时**协议先于实现**：先改两边的文档与夹具，再改代码。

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

**只接受 `true`。** `null` 与 `false` 在发布路径上一律拒绝 —— 不确定就当不能发。
把 `null` 当成「大概可以」是所有素材事故的开始。
- 上游的人格、台词、设定文本。内容束只送**帧**，不送**她**。

## 9. 一致性检查

```
python tools/check_bundle.py fixtures/bundle
```

检查项：字段与类型、版本 major、索引 ↔ meta 一致、PPM 头与尺寸、帧数连续、逐帧摘要、单元摘要、整束摘要。全部通过才 exit 0。

## 10. 本版不含（等真实需求再谈）

- 音频（与画面同源同步）
- 逐帧时长（变帧率、停留）
- 层（一个单元里多个可独立开关的层）
- 锚点（脚底、头心）与缩放提示
- 输出提示（调色板约束、抖动偏好）

这些都会改变渲染语义，**不要**用「加个可选字段」的方式偷渡进来。
