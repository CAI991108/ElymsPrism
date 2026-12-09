<div align="center">

<img src="docs/readme/mark.png" width="240" height="204" alt="ElymsPrism Y 精灵像素头像">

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
  <a href="CONTRIBUTING.md">贡献</a>
</p>

</div>

> **帧缓冲运行时：格 → 像素 → 表面。**
>
> 不是终端模拟器：不做 VT 解析、不做 PTY、不接管你的 shell。
> 它把帧缓冲画到任何表面 —— v0 先从字符格开始。

| 引擎 | 契约 | 生产 |
| :--- | :--- | :--- |
| **v0.1.1** · Rust 1.99.1 · 单静态 musl 二进制 | 内容束 v3（兼容 v2）· 严格解析 · 逐帧 SHA-256 · `public` 三态 | 101 s / 2560×1440 · 2026-11-23 发布 |
| [src/](src/README.md) · [ADR](docs/adr/) | [CONTRACT](docs/CONTRACT.md) · [schema](schema/bundle.schema.json) | [B 站](https://www.bilibili.com/video/BV157yHzjE1h/) · [生产回归](tests/shot_play_production.rs) |

## 这是什么

一条渲染阶梯：L1 ANSI 半块 + 真彩（v0 只做这级）→ L2 sixel / kitty → L3 浏览器（最后）→ L4 文件导出。

四条红线：不做 VT 解析、不做 PTY、不做终端模拟器；浏览器适配器最后。

## 一条帧流

```text
bundle/ → Bundle::load → Replayer → Framebuffer → AnsiAdapter → terminal
```

严格解析、纯函数渲染、只发脏 cell；换表面不改核心。契约 v3 的 `transparency` 是必有字段（`none` / `key`），v2 仍可读。

## 生产

- 2026-11-17：Shot 1（19.45 s / 583 帧）的角色 pane 由 `shot_play` 逐帧渲染，不是录屏素材。
- 2026-11-23：同一管线进入 101 s / 2560×1440 成片，[B 站](https://www.bilibili.com/video/BV157yHzjE1h/)。

## 快速开始

环境：Rust 1.99.1（`rust-toolchain.toml` 已钉）；Python 3.10+ 仅用于契约检查器。

```bash
python3 tools/check_bundle.py fixtures/bundle
cargo test
cargo run --example ansi_preview -- fixtures/bundle 0 4000
cargo build --release --target x86_64-unknown-linux-musl
```

## 状态

- L1 完成；103 tests + CI；单静态 musl 二进制。
- 当前内容 160 cells / 54–97 rows；无缩放、无 alpha 通道；key 透明已支持。
- 未做：L2 defer、浏览器最后、输入层 / pane 焦点暂缓；契约字段增删按 major。

## 内容边界

知道 `Elyms` 的名字；除 [README 头像](docs/readme/README.md)（发起人原创像素同人图，非官方素材）外，**不分发角色内容**：官方素材、录屏、贴图、音频、台词、设定文本、`public: false` 数据都不进 git；夹具全是合成源；上游私有，本仓不依赖（[边界](docs/UPSTREAM.md)）。

## 贡献

Issue / PR 都欢迎；任何改动走 PR，规则见 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可

MIT，见 [LICENSE](LICENSE)。引擎代码与合成夹具在 MIT 下；README 头像是发起人原创的像素同人图，不随 MIT 覆盖，角色 / 原作版权归原权利方。成片角色 / 素材 / 音乐版权归原权利方；演示链接只指向公开成片。

<div align="center">

<sub>ELYMS PRISM · FRAMEBUFFER RUNTIME · 2026</sub>

</div>
