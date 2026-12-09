# UPSTREAM —— 与私有实例仓的边界

> 本仓是**引擎**；上游是一个**私有实例仓**（Project Elyms）。
> 本仓不依赖上游：没有上游访问权，也能用 `fixtures/` 跑通测试。

## 1. 关系

| | 上游（实例，private） | 本仓（引擎） |
| --- | --- | --- |
| 装什么 | 人格、设定、资产、片子、决定、研究 | 渲染核心、表面适配器、舞台布局 |
| 依赖方向 | → 本仓（钉版本） | 不依赖上游 |
| 知道 Elyms 吗 | 是 | 知道名字；**不分发内容**（见 §3） |

## 2. 接口：内容束

两边只过一个东西：**内容束（content bundle）**，格式见 [CONTRACT.md](CONTRACT.md)。

- 一个 bundle 目录：`bundle.json` + `units/<slug>/`（PPM 帧 + `meta.json` + 逐帧哈希）。
- 引擎接受的是**目录路径**，不是 URL、不是数据库连接。
- 内容从哪来是上游的事；本仓只校验契约并渲染。

示例（合成夹具，随本仓分发）：

```bash
python3 tools/check_bundle.py fixtures/bundle
cargo run -- check fixtures/bundle
```

## 3. 本仓不放什么

- 官方素材、录屏、贴图、音频、台词、设定文本、人格文本。
- 任何 `public: false` 的内容 —— 包括测试夹具（夹具必须是合成源）。
- 上游的目录结构不作为本仓的代码结构。

**允许**：项目名 / 角色名 `Elyms`；指向公开成片的演示链接（见 README）。
2026-11-30 起，不再要求「本仓不认识任何角色」；边界从「名字」收窄到「内容 / 素材」。

## 4. 版本

| 项 | 值 |
| --- | --- |
| 本仓版本 | `v0.1.1`（2026-12-01）；`v0.1.0`（2026-11-30） |
| 支持的契约 major | `2`、`3` |
| 契约 v3 透明口径 | `{"mode":"none"}` 或 `{"mode":"key","color":"#RRGGBB"}`；见 [ADR-0002](adr/0002-contract-v3-transparency.md) |
| 上游钉的本仓版本 | 由上游维护；本仓不依赖具体钉法 |

契约任何字段增删 → **本仓升 major** → 在本文写迁移说明 → 上游更新钉版本。
协议先于实现；两边文档一起改。

### 迁移说明：v2 → v3（透明，2026-11-12）

- `units/<slug>/meta.json` 增加**必有** `transparency`：
  `{"mode":"none"}` 或 `{"mode":"key","color":"#RRGGBB"}`。
- 帧字节、摘要算法、索引字段不变 → 单元与整束摘要不变；生成端只改 meta 与两处 `version`。
- `bundle.version` 必须与每个 `meta.version` 完全相同。
- 检查器同时接受 2 和 3；Rust 解析器自 #12 起接受 2 与 3，并校验 `transparency`；
  L1 透明格自 #13 起按四情形半块 + `SGR 49` 渲染。

## 5. CI 不跨仓

本仓 CI 只用 `fixtures/` 下的合成源夹具：`fixtures/bundle`（1 单元 3 帧）、
`fixtures/bundle-multi`（2 单元 5 帧）、`fixtures/bundle-key`（契约 v3，2 单元 5 帧，
key / none 两种透明模式）。
**任何一边单独 clone 都能跑测试** —— 这条不为了优雅，为了断网、换机、上游私有化时
本仓还能验证。

## 6. 上游读取边界（给 agent）

- 上游默认**只读**：不改文件、不写 git、不构建、不安装。
- 只读契约相关字段（`version` / `grid` / `fps` / `frames` / `frame_pattern` /
  `pixel_format` / `public` / `sha256`），不复制或打印像素 / 内容。
- 需要上游改东西：在本仓 issue 里写请求，由上游执行；不要直接动上游。
- 超出范围时先停下来问。

## 7. 许可

本仓 MIT，见 [LICENSE](../LICENSE)。上游内容不在本仓许可范围内。
