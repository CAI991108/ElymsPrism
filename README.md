<div align="center">

<img src="docs/readme/mark.svg" width="64" height="64" alt="ElymsPrism 像素棱镜标记">

<h1>ELYMS PRISM</h1>

<p><code>FRAMEBUFFER RUNTIME</code> · CELL → PIXEL → SURFACE · 2026</p>

<p>
  <a href="#状态"><img src="https://img.shields.io/badge/L1-SHIPPED-2F5BFF?style=flat-square&labelColor=070B14" alt="L1：已交付"></a>
  <a href="docs/CONTRACT.md"><img src="https://img.shields.io/badge/CONTRACT-v3-5B7BFF?style=flat-square&labelColor=070B14" alt="内容束契约：v3"></a>
  <a href="https://www.bilibili.com/video/BV157yHzjE1h/"><img src="https://img.shields.io/badge/FILM-101s_%C2%B7_2K-C84B86?style=flat-square&labelColor=070B14" alt="成片：101 秒 · 2K"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/LICENSE-MIT-5A6785?style=flat-square&labelColor=070B14" alt="许可：MIT"></a>
  <a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/OPEN_REFINE-WELCOME-0E7C66?style=flat-square&labelColor=070B14" alt="开放共创：欢迎贡献"></a>
</p>

<p>
  <a href="#这是什么">概览</a> ·
  <a href="#快速开始">快速开始</a> ·
  <a href="docs/CONTRACT.md">契约</a> ·
  <a href="docs/UPSTREAM.md">上游边界</a> ·
  <a href="docs/adr/0001-stack.md">ADR</a> ·
  <a href="CONTRIBUTING.md">贡献</a>
</p>

</div>

> **帧缓冲运行时：格 → 像素 → 表面。**
>
> 不是终端模拟器。不做 VT 解析、不做 PTY、不接管你的 shell。
> 它把帧缓冲画到你能看见的任何表面上 —— v0 先从字符格开始。

| 引擎 · engine | 契约 · contract | 生产 · production |
| :--- | :--- | :--- |
| **v0.1.1**（2026-12-01）· Rust 1.99.1 · 单个静态二进制 · 纯函数渲染核心 + ANSI 半块适配器。 | 内容束 v3（兼容 v2）· 严格解析 · 逐帧 SHA-256 · `public` 三态。 | 2026-11-23 发布 101 s / 2560×1440 成片；角色 pane 由本仓逐帧渲染。 |
| [src/](src/README.md) · [ADR-0001](docs/adr/0001-stack.md) | [docs/CONTRACT.md](docs/CONTRACT.md) · [schema/](schema/bundle.schema.json) | [B 站](https://www.bilibili.com/video/BV157yHzjE1h/) · [生产回归](tests/shot_play_production.rs) |

## 这是什么

一条**渲染阶梯**，每级是一个表面适配器：

| 级 | 表面 | 状态 |
| --- | --- | --- |
| L1 | ANSI 半块 + 真彩（任何终端） | **v0 只做这一级** |
| L2 | sixel / kitty graphics | 未开工（defer） |
| L3 | 浏览器（DOM / canvas） | 未开工，**最后一级** |
| L4 | 文件导出（PNG / SVG / MP4） | 未开工 |

差异化在**内容表面**，不在 VT。造差异化，租 VT。

**四条红线：**

1. 不做 VT 解析
2. 不做 PTY
3. 不做终端模拟器
4. 浏览器适配器放在最后一级

## 一条帧流

```text
bundle/  ──→  Bundle::load  ──→  Replayer  ──→  Framebuffer  ──→  AnsiAdapter  ──→  terminal
PPM P6        strict parse       pure core      cells + pixels      dirty cells      true colour
```

- **解析是严格的**：未知键、重复键、错误的整数、坏摘要、不支持的 major —— 都在具体位置失败，不静默回退。
- **渲染是纯的**：`(PlaybackState, Time) → Framebuffer`；不碰终端、不读时钟、不做 I/O。
- **适配器只管表面**：L1 输出半块字符 + 真彩 SGR；透明格走四种情形和 `SGR 49`；只发脏 cell。
- 同一份帧流可以换表面；L2 / L3 只是后面的适配器，不改核心。

**契约 v3**：`transparency` 是必有字段 —— `{"mode":"none"}` 或 `{"mode":"key","color":"#RRGGBB"}`。

协议、schema、检查器、夹具、Rust 解析器与 L1 编码都已落地；v2 仍可读，`none` 路径逐字节不变。

## 用于生产

- **2026-11-17**：第一次进正式成片（Shot 1，19.45 s / 583 帧）。角色 pane 由 `examples/shot_play` 逐帧渲染：`--bundle` + `--timeline` + `--track char`，`--wait-for` / `--ready` 跟录制对齐，`--hold-ms` 保持尾帧。
- **2026-11-23**：一条 **101 s / 2560×1440** 的短片发布，使用同一管线。演示：[BV157yHzjE1h](https://www.bilibili.com/video/BV157yHzjE1h/)。

> Shot 1 里的角色不是录屏素材，是本仓画的。

## 快速开始

环境：Rust 1.99.1（`rust-toolchain.toml` 已钉）；Python 3.10+ 只用于契约检查器，纯标准库。

```bash
# 1. 校验契约夹具（Python 参考检查器）
python3 tools/check_bundle.py fixtures/bundle
python3 tools/check_bundle.py fixtures/bundle-multi
python3 tools/check_bundle.py fixtures/bundle-key

# 2. 同一个束走 Rust 解析器
cargo run -- check fixtures/bundle

# 3. 跑测试（103 个）
cargo test

# 4. 在终端里看一帧
cargo run --example ansi_preview -- fixtures/bundle 0 4000

# 5. 出静态二进制
cargo build --release --target x86_64-unknown-linux-musl
```

> `cargo test` 覆盖契约黄金 / 拒绝测试、渲染核心、ANSI 适配器、舞台布局、时间线、生产形状回归；CI 另跑 fmt / clippy / 静态二进制 / Python ↔ Rust 摘要一致性。

## 文档

| 路径 | 是什么 |
| --- | --- |
| [docs/CONTRACT.md](docs/CONTRACT.md) | 内容束 v3 —— 与上游实例仓之间**唯一**的接口 |
| [docs/UPSTREAM.md](docs/UPSTREAM.md) | 上游边界；本仓不依赖它 |
| [src/README.md](src/README.md) | 模块地图、性能信封、每个模块的命令 |
| [docs/adr/](docs/adr/) | 语言与栈（ADR-0001）、契约 v3 透明口径（ADR-0002） |
| [schema/bundle.schema.json](schema/bundle.schema.json) | 契约的机器可读版 |
| [fixtures/](fixtures/) | 三组合成源夹具；CI 的黄金样本 |

## 状态

| 项 | 状态 |
| :--- | :--- |
| **L1** | **完成**：契约解析、纯渲染核心、ANSI 半块适配器、舞台 pane、纯 tick 段轴、v3 透明格编码、生产形状回归。 |
| **验证** | **103 个测试** + CI（fmt / clippy / 静态二进制 / Python ↔ Rust 摘要一致）。 |
| **二进制** | 单个静态 musl 构建；真实 bundle 可按原生尺寸播放。 |
| **已知边界** | 输入 cell 宽 160、行数 54–97（由裁剪决定）；L1 无缩放、无 alpha 通道；key 透明已支持。预算见 [ADR-0001](docs/adr/0001-stack.md)。 |
| **下一步** | L1 稳定在 `v0.1.x`；L2（sixel / kitty）defer；浏览器适配器放在最后；输入层 / pane 焦点暂缓；契约字段增删按 major。 |

## 内容边界

本仓是 **ElymsPrism**：知道 `Elyms` 这个名字，但**不分发她的内容**。

- **允许**：项目名 / 角色名 `Elyms`；指向公开成片的演示链接。
- **不进 git**：官方素材、录屏、贴图、音频、台词、设定文本、任何 `public: false` 的内容。
- 内容只以**内容束目录**过界；测试夹具必须是合成源。
- 上游是一个**私有实例仓**（Project Elyms）；本仓不依赖它 —— clone 本仓 + `fixtures/` 就能跑测试，断网、换机、上游私有化都不影响。

## 贡献

欢迎提意见、一起 refine 方向：bug、契约问题、适配器建议都走 Issue；改动走 PR。

任何改动（文档、脚本、夹具）都必须走 PR；分支命名、收工检查与 PR 清单见 [CONTRIBUTING.md](CONTRIBUTING.md)。分支保护要求 Code Owner review，禁止自开自合。

## 许可

MIT，见 [LICENSE](LICENSE)。引擎代码与合成夹具都在 MIT 下。

成片里的角色、素材与音乐版权归原权利方，不在本仓许可范围内；演示链接只是指向公开成片。README 的像素棱镜标记是手绘 SVG，来源与口径见 [docs/readme/README.md](docs/readme/README.md)。

<div align="center">

<sub>ELYMS PRISM · FRAMEBUFFER RUNTIME · 2026</sub>

</div>
