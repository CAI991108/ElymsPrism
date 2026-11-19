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

v0/L1 已完成：#1–#5 全部闭环（契约解析、纯渲染核心、ANSI 半块适配器、舞台 pane），加上 v3 透明格编码（#13）与生产形状重放（`tests/shot_play_production.rs`）共 94 个测试与 CI 通过；真实 bundle 已能按原生尺寸播放。2026-11-16 清晰度定案 L1 160；Shot 1 v0 的多窗口共享时间轴切片已跑（#15，`faf351e`）。

**2026-11-17：引擎第一次进正式成片。** 上游 Shot 1 的 base 基线录完（19.45 s / 583 帧），
角色 pane 由本仓的 `shot_play` 例程逐帧渲染 —— `--bundle` + `--timeline` + `--track char`，
`--wait-for` / `--ready` 跟录制对齐，`--hold-ms` 保持尾帧。成片里的角色不是录屏素材，是本仓画的。
跑的仍是开发树里的 `examples/shot_play`，不是发布二进制；钉版本因此还是 `pending`。

当前上游基线（2026-11-13）：`assets/bundles/shot0-2026-11-13`，19 个单元 / 1,783 帧 / 139.6 MB，契约 3.0；五种 grid（160×90、160×97、160×72、160×54 等），`transparency: none`。旧的 13 个 bundle / 27 单元已退出 git，移到上游 work/retired。

L1 已知边界：当前输入 cell 宽 160；行数由裁剪比例决定（54–97）。L1 无缩放、帧里没有 alpha 通道；本批 shot0 全为 `transparency: none`，但引擎已支持 key 透明（#13）。字节预算口径见 [ADR-0001](docs/adr/0001-stack.md)，输入与 L2 尚未做。

**契约 v3（2026-11-12）**：`transparency` 口径已定稿（[ADR-0002](docs/adr/0002-contract-v3-transparency.md)）。协议侧（契约 / schema / 检查器 / `fixtures/bundle-key`）、Rust 解析器（[#12](https://github.com/CAI991108/ElymsPrism/issues/12)）与 L1 透明格编码（[#13](https://github.com/CAI991108/ElymsPrism/issues/13)，四情形半块 + `SGR 49`）均已落地；`transparency: none` 路径逐字节不变。

| 路径 | 是什么 |
| --- | --- |
| docs/CONTRACT.md | 内容束 v3 —— 与上游仓库之间**唯一**的接口 |
| docs/UPSTREAM.md | 唯一一扇通向上游的门 |
| docs/adr/0001-stack.md | 语言与栈决定：Rust 1.99.1（4K / 60 fps 方向） |
| docs/adr/0002-contract-v3-transparency.md | 契约 v3 的透明口径（键色 → L1 `SGR 49` / L2 alpha） |
| schema/bundle.schema.json | 契约的机器可读版（bundle 索引 + 单元 meta） |
| fixtures/bundle/ | 单单元 3 帧合成夹具，CI 的黄金样本 |
| fixtures/bundle-multi/ | 两单元 5 帧合成夹具，覆盖索引 / 排序 |
| fixtures/bundle-key/ | 契约 v3 两单元 5 帧：key 与 none 两种透明模式 |
| tools/check_bundle.py | 契约的一致性检查器（纯标准库，接受 major 2 与 3） |
| src/bundle/ | 契约严格解析器：PPM P6、索引 ↔ meta、SHA-256（major 2 + 3，含 transparency） |
| src/render/ | 纯渲染核心：Framebuffer / Layer / Replayer（不碰终端、不读时钟） |
| src/render/timeline.rs | 纯 tick 段轴：Timeline / Track / Segment（hold / loop） |
| src/playback.rs | host 侧段轴 JSON 校验；不进 bundle 契约 |
| examples/shot_play.rs | 多窗口播放器：一进程一路，共享起始时刻，`--hash` / `--at` |
| src/adapter/ | ANSI 半块适配器：真彩 SGR、透明四情形 + `SGR 49`、脏 cell、游程、同步刷新 |
| src/stage/ | 舞台 pane 分区：Layout / Stage / PaneView、边框与最小尺寸 |
| src/ | Rust 引擎（库 + CLI）；构建、测试、性能见 [src/README.md](src/README.md) |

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

## 下一阶段

契约 v3（透明口径）的协议侧、Rust 解析器（#12）与 L1 透明格编码（#13）已完成；本批 shot0 是 `transparency: none`，透明能力已可由 key 束使用。

当前上游已把 19 个 shot0 单元迁到 v3 并落在 `assets/bundles/shot0-2026-11-13`；引擎现在能读取并通过检查。清晰度已定 L1 160（不做 2×/L2）。Shot 1 v0 已能按 host 侧段轴多窗口同步播放（8 窗口 + 2 终端，584 ticks，两次哈希一致）。

**Shot 1 已经交付，#14 / #17 已按实物改写（2026-11-17）。** 上游录完 base 基线并合成整片，角色 pane 就是本仓画的。两票不再悬着等一个没有实物的交付面：**#14** 收窄成「引擎只负责角色 pane，其余 pane 是租来的真实终端」，并要收口 #16（宿主 cue/事件流 —— 这支成片没用到它）；**#17** 改成对照成片的验收，四条判据里第 1 条已经落进 CI：`tests/shot_play_production.rs` 用合成夹具锁了 148 / 436 tick 两个生产形状的黄金摘要。**四条判据 2026-11-17 全部跑过，#14 / #16 / #17 均已关票。**

其余决策票按 2026-11-12 的真实需求收窄：[#6](https://github.com/CAI991108/ElymsPrism/issues/6) L2 **defer**（[#7](https://github.com/CAI991108/ElymsPrism/issues/7) 继续 blocked）、[#8](https://github.com/CAI991108/ElymsPrism/issues/8) / [#9](https://github.com/CAI991108/ElymsPrism/issues/9) 输入层**暂缓**。[#11](https://github.com/CAI991108/ElymsPrism/issues/11)（播放状态机）已于 2026-11-17 关闭 —— #15 实现了它，剩余语义转入 [#18](https://github.com/CAI991108/ElymsPrism/issues/18)（583.5 取整 / 切点归属 / pause-seek / 多窗口同步）。上游资产制作仍由 Project Elyms 负责，本仓只消费契约 v2/v3 bundle。

## 内容从哪来

上游是 [Project Elyms](https://github.com/CAI991108/Project-Elyms)：人格、资产、片子、决定都在那边。
**那边没有的东西**：本仓不认识曳尔沐，不需要也不允许出现她的名字、台词、设定或资产。

素材不进 git，所以 clone 本仓看不到任何内容 —— 这是设计。取内容走 [docs/UPSTREAM.md](docs/UPSTREAM.md)。

## 许可

MIT，见 [LICENSE](LICENSE)。
