# ElymsPrism

**帧缓冲运行时：格 → 像素 → 表面。** 不是终端模拟器。

> 它不做 VT 解析、不做 PTY、不接管你的 shell。
> 它把帧缓冲画到你能看见的任何表面上 —— 先从字符格开始。

**v0.1.1（2026-12-01）**：L1 完成；**103 个测试** + CI 通过；契约 v2/v3；
已用于一条 2026-11-23 发布的 2K 成片。

## 这是什么

一条**渲染阶梯**，每级是一个表面适配器：

| 级 | 表面 | 状态 |
| --- | --- | --- |
| L1 | ANSI 半块 + 真彩（任何终端） | **v0 只做这一级** |
| L2 | sixel / kitty graphics | 未开工（defer） |
| L3 | 浏览器（DOM / canvas） | 未开工，**最后一级** |
| L4 | 文件导出（PNG / SVG / MP4） | 未开工 |

## 这不是什么（四条红线）

1. 不做 VT 解析
2. 不做 PTY
3. 不做终端模拟器
4. 浏览器适配器放在最后一级

差异化在**内容表面**，不在 VT。造差异化，租 VT。

## 用于生产

- **2026-11-17**：第一次进正式成片（Shot 1，19.45 s / 583 帧）。角色 pane 由
  `examples/shot_play` 逐帧渲染 —— `--bundle` + `--timeline` + `--track char`，
  `--wait-for` / `--ready` 跟录制对齐，`--hold-ms` 保持尾帧。成片里的角色不是录屏素材，是本仓画的。
- **2026-11-23**：一条 **101 s / 2560×1440** 的短片发布，使用同一管线。
  演示：[BV157yHzjE1h](https://www.bilibili.com/video/BV157yHzjE1h/)。

## 状态

- **L1 完成**：契约解析、纯渲染核心、ANSI 半块适配器、舞台 pane、纯 tick 段轴、
  v3 透明格编码（四情形半块 + `SGR 49`）、生产形状回归。
- **103 个测试** + CI；单二进制（musl target）；真实 bundle 可按原生尺寸播放。
- **L1 已知边界**：输入 cell 宽 160；行数由裁剪比例决定（54–97）；L1 无缩放、
  帧里没有 alpha 通道；key 透明已支持。字节预算口径见
  [ADR-0001](docs/adr/0001-stack.md)。
- **尚未做**：L2（sixel / kitty）defer；浏览器适配器放在最后；输入层 / pane 焦点暂缓。

## 契约 v3

`transparency` 口径已定稿（[ADR-0002](docs/adr/0002-contract-v3-transparency.md)）：
`{"mode":"none"}` 或 `{"mode":"key","color":"#RRGGBB"}`。协议侧（契约 / schema /
检查器 / `fixtures/bundle-key`）、Rust 解析器与 L1 透明格编码均已落地；
`transparency: none` 路径逐字节不变。契约 v2 仍可读。

| 路径 | 是什么 |
| --- | --- |
| `docs/CONTRACT.md` | 内容束 v3 —— 与上游实例仓之间**唯一**的接口 |
| `docs/UPSTREAM.md` | 上游边界（私有实例仓；本仓不依赖它） |
| `docs/adr/0001-stack.md` | 语言与栈：Rust 1.99.1（4K / 60 fps 方向） |
| `docs/adr/0002-contract-v3-transparency.md` | 契约 v3 的透明口径（键色 → L1 `SGR 49` / L2 alpha） |
| `schema/bundle.schema.json` | 契约的机器可读版（bundle 索引 + 单元 meta） |
| `fixtures/bundle/` | 单单元 3 帧合成夹具，CI 的黄金样本 |
| `fixtures/bundle-multi/` | 两单元 5 帧合成夹具，覆盖索引 / 排序 |
| `fixtures/bundle-key/` | 契约 v3 两单元 5 帧：key 与 none 两种透明模式 |
| `tools/check_bundle.py` | 契约的一致性检查器（纯标准库，接受 major 2 与 3） |
| `src/bundle/` | 契约严格解析器：PPM P6、索引 ↔ meta、SHA-256（major 2 + 3，含 transparency） |
| `src/render/` | 纯渲染核心：Framebuffer / Layer / Replayer（不碰终端、不读时钟） |
| `src/render/timeline.rs` | 纯 tick 段轴：Timeline / Track / Segment（hold / loop） |
| `src/playback.rs` | host 侧段轴 JSON 校验；不进 bundle 契约 |
| `examples/shot_play.rs` | 多窗口播放器：一进程一路，共享起始时刻，`--hash` / `--at` |
| `src/adapter/` | ANSI 半块适配器：真彩 SGR、透明四情形 + `SGR 49`、脏 cell、游程、同步刷新 |
| `src/stage/` | 舞台 pane 分区：Layout / Stage / PaneView、边框与最小尺寸 |
| `src/` | Rust 引擎（库 + CLI）；构建、测试、性能见 [src/README.md](src/README.md) |

## 跑起来

```bash
python3 tools/check_bundle.py fixtures/bundle
python3 tools/check_bundle.py fixtures/bundle-multi
python3 tools/check_bundle.py fixtures/bundle-key
cargo test
cargo run -- check fixtures/bundle
cargo run --example ansi_preview -- fixtures/bundle 0 4000
cargo run --example stage_preview -- fixtures/bundle 0 4000
cargo run --example stage_play -- fixtures/bundle 0 8
cargo run --example stage_demo -- 8
cargo run --example ansi_play -- <bundle-dir> 0 12
cargo build --release --target x86_64-unknown-linux-musl
```

## 内容边界

本仓是 **ElymsPrism**：知道 `Elyms` 这个名字，但**不分发她的内容**。

- **允许**：项目名 / 角色名 `Elyms`；指向公开成片的演示链接。
- **不进 git**：官方素材、录屏、贴图、音频、台词、设定文本、任何 `public: false` 的内容。
- 内容只以**内容束目录**过界；测试夹具必须是合成源。
- 上游是一个**私有实例仓**（Project Elyms）；本仓不依赖它 —— clone 本仓 +
  `fixtures/` 就能跑测试，断网、换机、上游私有化都不影响。

## Roadmap

- L1 稳定在 `v0.1.x`；契约字段增删按 major 升版。
- L2（sixel / kitty）在 L1 稳定后再开；浏览器适配器最后。
- 输入层 / pane 焦点、播放状态机余项（取整 / 切点归属 / pause-seek / 多窗口同步）
  按真实需求推进，不提前承诺。

## 许可

MIT，见 [LICENSE](LICENSE)。
