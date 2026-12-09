<div align="center">

<img src="docs/readme/mark.png" width="240" height="204" alt="ElymsPrism Y 精灵像素头像">

<h1>ELYMS PRISM</h1>

<p><code>FRAMEBUFFER RUNTIME</code> · CELL → PIXEL → SURFACE · 2026</p>

<p>
  <a href="src/README.md"><img src="https://img.shields.io/badge/L1-SHIPPED-2F5BFF?style=flat-square&labelColor=070B14" alt="L1：已交付"></a>
  <a href="docs/CONTRACT.md"><img src="https://img.shields.io/badge/CONTRACT-v3-5B7BFF?style=flat-square&labelColor=070B14" alt="内容束契约：v3"></a>
  <a href="https://www.bilibili.com/video/BV157yHzjE1h/"><img src="https://img.shields.io/badge/FILM-101s_%C2%B7_2K-C84B86?style=flat-square&labelColor=070B14" alt="成片：101 秒 · 2K"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/LICENSE-MIT-5A6785?style=flat-square&labelColor=070B14" alt="许可：MIT"></a>
  <a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/OPEN_REFINE-WELCOME-0E7C66?style=flat-square&labelColor=070B14" alt="开放共创：欢迎贡献"></a>
</p>

<p>
  <a href="#快速开始">快速开始</a> ·
  <a href="docs/CONTRACT.md">契约</a> ·
  <a href="docs/UPSTREAM.md">上游边界</a> ·
  <a href="CONTRIBUTING.md">贡献与建议</a>
</p>

</div>

> **帧缓冲运行时：格 → 像素 → 表面。**
>
> 不是终端模拟器：不做 VT 解析、不做 PTY、不接管你的 shell；
> 它把帧缓冲画到任何表面。

| 引擎 | 契约 | 生产 |
| :--- | :--- | :--- |
| **v0.1.1** · Rust 1.99.1 · 单静态 musl 二进制 | 内容束 v3（兼容 v2）· 严格解析 · 逐帧 SHA-256 · `public` 三态 | 101 s / 2560×1440 · 2026-11-23 发布 |
| [src/](src/README.md) · [ADR](docs/adr/) | [CONTRACT](docs/CONTRACT.md) · [schema](schema/bundle.schema.json) | [B 站](https://www.bilibili.com/video/BV157yHzjE1h/) · [生产回归](tests/shot_play_production.rs) |

## 一条帧流

```text
bundle/ → Bundle::load → Replayer → Framebuffer → AnsiAdapter → terminal
```

严格解析、纯函数渲染、只发脏 cell；换表面不改核心。

## 快速开始

环境：Rust 1.99.1（`rust-toolchain.toml` 已钉）；Python 3.10+ 仅用于契约检查器。

```bash
python3 tools/check_bundle.py fixtures/bundle
cargo test
cargo run --example ansi_preview -- fixtures/bundle 0 4000
cargo build --release --target x86_64-unknown-linux-musl
```

## 贡献与建议

Issue / PR 都欢迎；任何改动走 PR，规则见 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可

MIT，见 [LICENSE](LICENSE)。引擎代码与合成夹具在 MIT 下；README 头像是发起人原创像素同人图，不随 MIT 覆盖。角色 / 原作版权归原权利方；成片角色 / 素材 / 音乐版权归原权利方；演示链接只指向公开成片。

<div align="center">

<sub>ELYMS PRISM · FRAMEBUFFER RUNTIME · 2026</sub>

</div>
