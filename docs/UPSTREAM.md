# UPSTREAM —— 唯一一扇通往上游的门

> 本仓与上游 [Project Elyms](https://github.com/CAI991108/Project-Elyms) 之间的所有交互，都写在这一份文档里。
> **只读这一份。不要按上游的目录结构写代码** —— 目录会变，文档是契约。

## 1. 关系

| | 上游（实例） | 本仓（引擎） |
| --- | --- | --- |
| 装什么 | 人格、设定、资产、片子、决定、研究 | 渲染核心、表面适配器、舞台布局 |
| 知道对方吗 | 需要知道引擎地址与版本 | **不需要知道内容是什么** |

依赖方向：**上游 → 本仓**。本仓不依赖上游的任何东西，上游钉本仓的版本。

## 2. 上游有什么

| 要找 | 去哪 |
| --- | --- |
| 人格 / 设定 / 语气 | `persona/` |
| 原始素材（视频、截图） | `assets/raw/` —— **本地，git 忽略** |
| 解包资产（网格 / 贴图 / 动画） | `work/nte_extract/` —— **本地** |
| 已转换的单元 | `work/funnel/` —— **本地** |
| 外部事实与研究 | `docs/research/` |
| 决定 | `docs/adr/`、`docs/spec/` |
| 灵感与分流 | `docs/inbox/` |

⚠️ **素材不在 git 里。** clone 上游看不到任何媒体文件 —— 这是设计，不是缺陷。要内容就走 §4。

## 3. 本仓绝对不能有的东西

- 「异环」「曳尔沐」以及任何角色名、台词、设定文本。
- 官方素材、录屏、贴图、音频。
- 任何 `public: false` 的内容 —— 包括测试夹具（夹具必须是合成源）。

违反这条不是洁癖问题：**它决定本仓能不能独立发布。**

## 4. 怎么拿到内容

内容以**内容束**（content bundle）形式过界，格式见 [CONTRACT.md](CONTRACT.md)。

- 现在：手工生成一个 bundle 目录，指给引擎。
- 将来：上游的 `tools/funnel export` 直接产出 bundle。

引擎接受的是**目录路径**，不是 URL、不是数据库连接。内容从哪来是上游的事。

## 5. 版本

| 项 | 值 |
| --- | --- |
| 本仓支持的契约 major | `2`、`3`（解析器 [#12](https://github.com/CAI991108/ElymsPrism/issues/12) 与 L1 透明编码 [#13](https://github.com/CAI991108/ElymsPrism/issues/13) 均已完成） |
| 当前上游内容束（2026-11-13） | `assets/bundles/shot0-2026-11-13`：19 单元 / 1,783 帧 / 139.6 MB / 契约 3.0 / `transparency: none` |
| 本仓在成片里的位置（2026-11-17） | 上游 Shot 1 的角色 pane 由本仓 `shot_play` 例程渲染；成片 `shot1-full-1080p-bgm.mp4`，1920×1080 / 19.45 s / 583 帧 |
| 上游钉的本仓版本 | 见上游 `docs/ENGINE.md`（v0 未发布，故为 `pending`） |

**2026-11-17：本仓第一次进正式成片。** 上游 `tools/shot1/seg1.py` 与 `seg2.py` 起
`shot_play --bundle <束> --timeline <段轴> --track char`，由本仓逐帧输出 ANSI 半块到 foot；
`--wait-for` / `--ready` 跟录制对齐，`--hold-ms` 保持尾帧。
上游成片里那段角色**不是录屏素材，是本仓画的**。
这意味着引擎已经不只被「检查」过，而是被一条 19.45 s 的成片采纳过。

> 注意：这次跑的是开发树里的 `target/release/examples/shot_play`，**不是发布二进制**；
> 钉版本仍是 `pending`。等发版后要按 §5 的流程重新走一遍，确认同一束、同一段轴出同样字节。

**生产形状在本仓有回归测试。** `tests/shot_play_production.rs`（2026-11-17）用合成夹具复现两个
生产段轴形状 —— 148 ticks 与 436 ticks、30 fps、单 track `hold` —— 并锁了黄金摘要，
所以「引擎按这支成片的配置重放」在 CI 里可验，不需要上游的帧。它不覆盖录制握手
（`--wait-for` / `--ready` / `--hold-ms`），那只有真录一次才能验。

**变更流程**：契约任何字段增删 → 本仓升 major → 在本文档写迁移说明 → 上游更新 `docs/ENGINE.md` 的钉版本。
协议先于实现；两边文档一起改。

### 迁移说明：v2 → v3（透明，2026-11-12）

- `units/<slug>/meta.json` 增加**必有** `transparency`：`{"mode":"none"}` 或 `{"mode":"key","color":"#RRGGBB"}`（决定见 [ADR-0002](adr/0002-contract-v3-transparency.md)）。
- 帧字节、摘要算法、索引字段不变 → 单元与整束摘要不变；生成端只改 meta 与两处 `version`。
- `bundle.version` 必须与每个 `meta.version` 完全相同。
- 检查器已同时接受 2 和 3；引擎 Rust 解析器自 #12 起接受 2 与 3，并校验 `transparency`；L1 透明格自 #13 起按四情形半块 + `SGR 49` 渲染。
- 2026-11-13：上游已把 19 个 shot0 单元迁到 v3（`transparency: none`），引擎可读取；旧的 13 束/27 单元已退出上游 git，移到 work/retired。

## 6. CI 不跨仓

本仓的 CI 只用 `fixtures/` 下的合成源夹具：`fixtures/bundle`（1 单元 3 帧）、`fixtures/bundle-multi`（2 单元 5 帧）与 `fixtures/bundle-key`（契约 v3，2 单元 5 帧，key / none 两种透明模式）。
**任何一边单独 clone 都能跑测试** —— 这条不为了优雅，为了断网、换机、上游私有化时本仓还能验证。

## 7. Agent 读取上游的边界（2026-11-10 约定）

默认：**只读规格，不写上游**。除下面明确允许的范围外，先问再做。

### 长期只读（不用每次问）

- `assets/bundles/**/bundle.json`
- `assets/bundles/**/units/**/meta.json`
- `docs/ENGINE.md`
- 与引擎契约 / 版本相关的 ADR、spec 文档

只读这些文件的**规格字段**：`version`、`grid`、`fps`、`frames`、`frame_pattern`、`pixel_format`、`public`、`sha256`、单元数、文件数与大小。用于定位 bundle、校准性能、核对版本。

### 按任务授权（每次单独问）

- 帧字节、PPM 像素、音视频
- `persona/`、`assets/raw/`、`work/nte_extract/`
- 其他非引擎文档
- 复制或打印像素 / 内容
- 在上游运行会写文件的脚本、构建或安装

### 交接校验

- 允许运行 `tools/check_bundle.py <上游 bundle>` 作为交接门；只输出摘要（单元 / 帧数 / 尺寸 / 摘要），不打印或复制像素。
- 如需复制 / 打印像素，按任务单独授权。
- 不手改 bundle；要改就让上游生成器重产，或在本仓开契约票。

### 写入

- 本仓（ElymsPrism）正常编辑、commit、push。
- 上游默认**永不写入**：不改文件、不 git 写、不构建 / 安装、不生成缓存。
- 需要上游改东西：在本仓 `docs/UPSTREAM.md` 或 issue 写请求，由你 / 上游执行；不要直接动上游。

### 内容与耦合

- 上游素材、角色 / 作品名、台词、设定不进入本仓、issue、聊天、测试夹具；夹具必须合成源。
- 引擎不按上游目录结构写代码；只接收 bundle 目录路径，契约以 `docs/CONTRACT.md` 为准。
- CI 只用自己的 `fixtures/bundle`，不引用上游路径 / 资产。

### 审计

- 每次读上游，在 issue / ADR / commit 里写清楚读了哪些**路径**和用途；不记录内容。
- 超出上述范围时，先停下来问。
