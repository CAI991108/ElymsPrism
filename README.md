# ElymsPrism

**帧缓冲运行时：格 → 像素 → 表面。** 不是终端模拟器。

> 它不做 VT 解析、不做 PTY、不接管你的 shell。
> 它把帧缓冲画到你能看见的任何表面上 —— 先从字符格开始。

## 这是什么

一条**渲染阶梯**，每级是一个表面适配器：

| 级 | 表面 | 状态 |
| --- | --- | --- |
| L1 | ANSI 半块 + 真彩（任何终端） | **v0 只做这一级** |
| L2 | sixel / kitty graphics | 未开工 |
| L3 | 浏览器（DOM / canvas） | 未开工，**最后一级** |
| L4 | 文件导出（PNG / SVG / MP4） | 未开工 |

## 这不是什么（四条红线）

1. 不做 VT 解析
2. 不做 PTY
3. 不做终端模拟器
4. 浏览器适配器放在最后一级

差异化在**内容表面**，不在 VT。造差异化，租 VT。

## 现在到哪了

v0/L1 已完成：#1–#5 全部闭环（契约解析、纯渲染核心、ANSI 半块适配器、舞台 pane），63 个测试与 CI 通过；真实 bundle 已能按原生尺寸播放。

当前上游基线（2026-11-12）：13 个 bundle / 27 个单元 / 740 帧。动画是 160×90 / 30fps（6 段、315 帧）；另有 320×90/120 与 550×336/240 的 1fps 姿态 92 帧、6 个键色 cutout 单元、以及 3 个 chatbox 单元 18 帧。960×360 已取消，当前最大单元是 550×336。

L1 已知边界：动画目标为 160×90 格；更大尺寸是 1fps 姿态；L1 无缩放、无 alpha。字节预算口径见 [ADR-0001](docs/adr/0001-stack.md)，输入与 L2 尚未做。

| 路径 | 是什么 |
| --- | --- |
| docs/CONTRACT.md | 内容束 v2 —— 与上游仓库之间**唯一**的接口 |
| docs/UPSTREAM.md | 唯一一扇通向上游的门 |
| docs/adr/0001-stack.md | 语言与栈决定：Rust 1.99.1（4K / 60 fps 方向） |
| schema/bundle.schema.json | 契约的机器可读版 |
| fixtures/bundle/ | 单单元 3 帧合成夹具，CI 的黄金样本 |
| fixtures/bundle-multi/ | 两单元 5 帧合成夹具，覆盖索引 / 排序 |
| tools/check_bundle.py | 契约的一致性检查器（纯标准库） |
| src/bundle/ | 契约 v2 严格解析器：PPM P6、索引 ↔ meta、SHA-256 |
| src/render/ | 纯渲染核心：Framebuffer / Layer / Replayer（不碰终端、不读时钟） |
| src/adapter/ | ANSI 半块适配器：真彩 SGR、脏 cell、游程、同步刷新 |
| src/stage/ | 舞台 pane 分区：Layout / Stage / PaneView、边框与最小尺寸 |
| src/ | Rust 引擎（库 + CLI）；构建、测试、性能见 [src/README.md](src/README.md) |

```bash
python3 tools/check_bundle.py fixtures/bundle
python3 tools/check_bundle.py fixtures/bundle-multi
cargo test
cargo run -- check fixtures/bundle
cargo run --example ansi_preview -- fixtures/bundle 0 4000
cargo run --example stage_preview -- fixtures/bundle 0 4000
cargo run --example stage_play -- fixtures/bundle 0 8
cargo run --example stage_demo -- 8
cargo run --example ansi_play -- <bundle-dir> 0 12
cargo build --release --target x86_64-unknown-linux-musl
```

## 下一阶段

下一阶段的决策票已经建好：

- [决定：L2 第一版协议、目标终端与验收（sixel / kitty graphics）](https://github.com/CAI991108/ElymsPrism/issues/6)
- [决定：舞台 pane 焦点与输入模型（应用层）](https://github.com/CAI991108/ElymsPrism/issues/8)
- [决定：播放状态机与时间线（应用层）](https://github.com/CAI991108/ElymsPrism/issues/11)
- [契约：v3 候选字段与升级口径（逐帧时长 / 图层 / 音频 / 锚点 / 转场）](https://github.com/CAI991108/ElymsPrism/issues/10)

实现票 [适配器：L2 图像表面第一版（按 #6 决策）](https://github.com/CAI991108/ElymsPrism/issues/7) 与 [应用层：pane 焦点与键鼠事件路由（按 #8 决策）](https://github.com/CAI991108/ElymsPrism/issues/9) 已建，分别阻塞在对应的决策票后面。上游资产制作仍由 Project Elyms 负责，本仓只消费契约 v2 bundle。

## 内容从哪来

上游是 [Project Elyms](https://github.com/CAI991108/Project-Elyms)：人格、资产、片子、决定都在那边。
**那边没有的东西**：本仓不认识曳尔沐，不需要也不允许出现她的名字、台词、设定或资产。

素材不进 git，所以 clone 本仓看不到任何内容 —— 这是设计。取内容走 [docs/UPSTREAM.md](docs/UPSTREAM.md)。

## 许可

MIT，见 [LICENSE](LICENSE)。
