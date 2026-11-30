# ADR-0001：引擎语言与栈 — Rust

- 状态：**Accepted**
- 日期：2026-11-10
- 关联：[#1](https://github.com/CAI991108/ElymsPrism/issues/1)，后续 #2–#5
- 决策者：CAI991108（确认）

## 背景

本仓是帧缓冲运行时，v0 只做 L1：ANSI 半块 + 真彩。语言与栈是 #1 的唯一决策，必须按四条标准选，不能因为别的项目用某个语言就跟着选。

四条标准：

1. Arch 那台机器上一条命令构建；
2. 单帧 ANSI 编码在 1 ms 量级；
3. 能出单个静态二进制；
4. 确定性黄金测试好写。

本轮补充了两个长期约束：

- 终极目标是 **4K / 60 fps**；Rust 的零 GC、无运行时和可预测延迟比“少装一点工具链”更重要；
- 上游资产的单元可能更高清、帧数可能更多。**160×90 只是 L1 终端的最小测试，不是唯一的性能目标。**

2026-11-10 只读规格授权后，本 ADR 读取了上游 `assets/bundles/chatbox-2026-11-10/bundle.json`、三个 `units/*/meta.json` 与 `docs/ENGINE.md`；没有直接查看帧像素，只通过本仓 `tools/check_bundle.py` 读取帧字节做交接摘要校验；没有读取 `persona/`、`assets/raw/` 或 `work/nte_extract/`，也没有复制内容。2026-11-10 的真实 bundle 是 **3 单元 / 18 帧**，grid 为 **320×90、320×120、960×360 cells**（HD 单元为 960×720 像素），fps 为 1；2026-11-12 的基线已更新，见下文「上游基线更新（2026-11-12）」。性能标准按**参数化信封**定义，真实规模以 bundle 的 `grid` / `frames` 为准；合成夹具只使用尺寸，不使用上游像素。上游访问边界见 [docs/UPSTREAM.md](../UPSTREAM.md) §6，审计见下文。

## 决策

采用 **Rust 1.99.1**，Cargo 构建，edition 2024。

- 工具链由 `rust-toolchain.toml` 固定：Rust 1.99.1、rustfmt、clippy、`x86_64-unknown-linux-musl` target。
- #1 不引入任何第三方 crate；#2 再按需引入 `serde`、`serde_json`、`sha2`，并提交 `Cargo.lock`。
- 源码布局：`Cargo.toml` 在仓库根；`src/lib.rs` 是库，`src/main.rs` 是 CLI；`tests/` 放集成测试；`benches/` 放合成压测。`target/` 不进 git。
- release profile：`opt-level = 3`、`lto = "fat"`、`codegen-units = 1`、`panic = "abort"`、`strip = true`。
- 静态构建命令：

```bash
cargo build --release --target x86_64-unknown-linux-musl
```

输出在 `target/x86_64-unknown-linux-musl/release/elymsprism`。

## 已排除的选项

- **Go**：选型阶段评估过；终极 4K / 60 fps 的零 GC 路径与用户明确接受 Rust 的依赖/编译成本，使 Rust 更合适。本 ADR 不再重新比较。
- **Zig**：pre-1.0，构建与标准库 API 仍会变；Arch 包会额外拉 LLVM 22。
- **C**：安装和二进制最小，但 #2 的严格解析、错误定位、SHA-256 与黄金测试都要更多手写代码和手动内存管理。

## 性能信封（验证标准）

不是单一数字，而是分层验收：

| 层级 | 画布 | 目标 | 当前状态 |
| --- | --- | --- | --- |
| **L1 最小** | 160×90 cells | ANSI 编码 <1 ms/帧；稳态脏帧 ≤100 KiB，全帧/场景切换 ≤256 KiB | 合成全帧 55,765 B；真实内容按格折算约 190–238 KB；25-cell 脏帧 267 B；见下「字节预算口径」 |
| **真实资产尺寸（2026-11-10）** | 320×90 / 320×120 / 960×360 cells | 1 fps；per-size 字节预算见下 | 实测 full 0.46 / 0.61 / 4.55 MB；dirty 50–127 / 125–242 / 1.09–1.60 MB；编码 full 0.55 / 0.75 / 7.16 ms |
| **Core / 4K（仓内信封）** | 1920×1080 cells（1920×2160 像素，半块） | 纯核心 60 fps，即 ≤16.67 ms/帧 | 合成 fill 1.737 ms/帧 ≈ 576 fps，约 9.6× 余量 |
| **4K UHD 半块（契约精确）** | 3840×1080 cells（3840×2160 像素） | 纯核心 60 fps，即 ≤16.67 ms/帧 | #3 render_into 6.496 ms/帧 ≈ 154 fps，约 2.6× 余量 |
| **4K ANSI** | 1920×1080 cells（仓内信封口径） | **不是 L1 终端目标** | 最坏情况 63.604 ms/帧、约 72.0 MiB（75.5 MB）/帧；受输出带宽限制 |

注（2026-11-12）：960×360 单元已取消；当前资产为 160×90/30fps 动画、320×90/120 与 550×336/240 的 1fps 姿态、以及 160×90 键色 cutout。上表 960×360 行保留为 2026-11-10 的历史测量，不代表当前资产；550×336 尚无 ANSI 实测。

**为什么把 4K ANSI 单独列出来：** 4K 半块画布有 2,073,600 个 cell；即使压到 7 B/cell，一帧也有约 14.5 MB，60 fps 就是约 870 MB/s。这不是终端能承受的路径。4K / 60 fps 的目标落在**纯核心**和后续表面（L2/L3/L4），不是 L1 ANSI。L1 只对 160×90 负责。

**口径修正（#3）：** CONTRACT §4 规定一格 = 1 列 × 2 像素，所以 4K UHD 半块需要 **3840×1080 格**，而不是 1920×1080 格。上表把「仓内信封」与「契约精确」分开；原「1920×1080 cells = 3840×2160 像素」是笔误，1920×1080 格实际是 1920×2160 像素。4K ANSI 行仍按仓内 1920×1080 格口径；按契约精确 4K 只会更差，结论不变。

**字节预算口径（2026-11-10，决定 A）：**

| 尺寸 | 稳态脏帧 | 全帧 / 场景切换 |
| --- | --- | --- |
| 160×90 | 100 KiB | 256 KiB |
| 320×90 | 160 KiB | 512 KiB |
| 320×120 | 256 KiB | 768 KiB |
| 960×360 | 2 MiB | 5 MiB |

- 100 KiB = 102,400 B；KiB / MiB 按 1024。160×90 的预算是整个 stage（含所有 pane）；真实尺寸的预算是单 pane / 单画面，1 fps；多 pane 同时显示时相加。
- 预算是上限，不是目标值；实测见「ANSI 适配器 160×90 实测」与「舞台 pane 分区」。
- 超出预算不要用有损量化硬压；出口是 L2，或减少可见 pane / 降尺寸。

## 证据

### 工具链

```
rustc 1.99.1 (58cf8f9c3 2026-10-13)
cargo 1.99.1 (5f94df478 2026-08-27)
rustup 1.29.3 (edbc831ce 2026-11-02)
targets: x86_64-unknown-linux-gnu, x86_64-unknown-linux-musl
components: cargo, clippy, rust-std, rustc, rustfmt
```

安装方式：rustup，最小 profile + clippy + rustfmt + musl target。实际占用：`~/.rustup` 842M、`~/.cargo` 21M。Arch 的 pacman 替代方案是 `rust` + `rust-musl`，约 117/453 MiB；本机因 sudo 需要密码而使用用户级 rustup。额外安装成本已由决策者明确接受。

### 构建与静态检查

```bash
cargo build --release
cargo build --release --target x86_64-unknown-linux-musl
./target/x86_64-unknown-linux-musl/release/elymsprism --version
```

结果：

```
elymsprism 0.1.0
ELF 64-bit LSB pie executable, x86-64, static-pie linked, stripped
ldd: statically linked
readelf: no NEEDED entries; no PT_INTERP
size: 381K (musl), 286K (gnu)
env -i: --version / --help 正常
```

### 测试

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --release
```

全部通过；CLI 集成测试 3 个（`--version`、`--help`、未知参数退出码 2）。

### 合成压测

```bash
cargo bench --bench stack_probe
```

单线程、预热 buffer、最坏情况逐 cell SGR、不做 dirty cell / 游程：

```
grid             cells    encode ms        fps  bytes/frame        MiB/s    fill ms
-----------------------------------------------------------------------------------
160x90           14400        0.442     2260.0       524434       1130.3      0.012
320x90           28800        0.876     1141.9      1048900       1142.3      0.023
320x120          38400        1.166      857.7      1398620       1144.1      0.032
960x360         345600       10.552       94.8     12587372       1137.6      0.279
1920x1080      2073600       63.604       15.7     75524570       1132.4      1.737
```

读法：

- **160×90：0.442 ms/帧**，低于 1 ms；最坏情况 524,434 B/帧，**高于 100 KB**。这是预期的：这里故意用最笨的逐 cell 编码来测 CPU 上限；#4 的 dirty cell + 游程已在内容型 160×90 帧上压到 55,765 B。
- **真实资产尺寸（2026-11-10）：320×90 0.876 ms、320×120 1.166 ms、960×360 10.552 ms**。320×120 已超过 1 ms，说明 1 ms 只属于 L1 的 160×90，不能外推到所有画布；960×360 在 60 fps 的 CPU 上限（16.67 ms）内，但最坏情况约 12.0 MiB/帧的输出对终端不现实。2026-11-10 的资产是 1 fps；2026-11-12 的动画是 160×90/30fps，见「上游基线更新（2026-11-12）」。
- **4K 核心 fill：1.737 ms/帧 ≈ 576 fps**，相对 60 fps 有约 9.6× 余量。这是合成 fill 的证据；真实核心 API 的复测见下一节。
- **4K ANSI：63.604 ms/帧 ≈ 15.7 fps**，输出约 72.0 MiB（75.5 MB）/帧。这不是 Rust 的问题，是字节输出带宽；所以不要把 4K / 60 fps 绑在 L1 ANSI 上。
- 编码循环按每个 case 约 50M cells 取迭代数（160×90 ≈ 3,472 帧，960×360 ≈ 144 帧，4K ≈ 24 帧），fill 循环约 500M cells；表中的 ms / fps 是稳态每帧值。

### 渲染核心 4K 复测（#3）

`cargo bench --bench render_core` 用真实 `Framebuffer` / `Replayer`，合成帧，不读上游内容：

| 档 | 格 | 像素 | render_into | 60 fps 余量 |
| --- | --- | --- | --- | --- |
| 仓内既有 core 信封 | 1920×1080 | 1920×2160 | 3.404 ms/帧 ≈ 294 fps | 4.9× |
| 契约精确 4K UHD 半块 | 3840×1080 | 3840×2160 | 6.496 ms/帧 ≈ 154 fps | 2.6× |

两档都低于 16.67 ms；`render_into` 复用调用方的 framebuffer，热路径不逐帧分配。

### ANSI 适配器 160×90 实测（#4）

`cargo bench --bench ansi_adapter`，合成 160×90 内容型画面（大块同色 + 8 个色块），不是上游像素：

| 帧 | 脏 cell | runs | 字节 | 编码 |
| --- | --- | --- | --- | --- |
| 全帧（首次） | 14,400 | 392 | 55,765 B（3.87 B/cell） | 0.096 ms |
| 脏帧（25 cell） | 25 | 5 | 267 B | 0.020 ms |

按 2026-11-10 口径：全帧 ≤256 KiB、稳态脏帧 ≤100 KiB；25-cell 脏帧只重画 25 个 cell。预算依赖内容有可合并的游程和脏 cell：任意每格唯一色的全帧无法在无损真彩下压到 7 B/cell，也不在本票「不要有损量化」的范围内。适配器测试把 ANSI 子集解码回 PPM，三帧夹具的 SHA-256 与源文件完全相同。

### 舞台 pane 分区（#5）

`src/stage/` 在应用层把一块 canvas 切成 pane，渲染核心不知道 pane：

- `Layout` 支持 Columns / Rows 二进制切分、`Ratio`、1-cell 边框、`PaneSpec` 最小尺寸；
- 求解器把 ratio clamp 到最小尺寸，放不下时返回错误，不生成 0 格 pane；
- `Stage` 拥有一块根 `Framebuffer`，`PaneView` 是裁剪到 pane 的本地视图；
- 160×90 两栏（左：单元帧；右：静态文本）通过；160×90 最小 pane 1 格；嵌套切分与 960×360 / 1920×1080 合成画布通过；
- 组合不压缩：960×360 的历史测量是 full 4.55 MB / dirty 1.1–1.6 MB，多 pane 相加；布局不改变这个带宽事实。真实测量见 #4；该单元在 2026-11-12 已取消。

### 上游只读审计（2026-11-10）

读取的规格路径：

- `~/项目/Project-Elyms/assets/bundles/chatbox-2026-11-10/bundle.json`
- `~/项目/Project-Elyms/assets/bundles/chatbox-2026-11-10/units/*/meta.json`（3 个）
- `~/项目/Project-Elyms/docs/ENGINE.md`
- 目录名清单（`work/`、`tools/`、`docs/`、`assets/bundles/`；只列名字）

只读取 manifest / meta / engine 文档与目录名；未直接查看 PPM 像素内容；`check_bundle.py` 为交接校验读取了帧字节并计算 SHA-256，只输出 `3 unit(s), 18 frame(s), contract 2.0` 的摘要，全部单元 OK；未打印 / 复制像素。未读取 `persona/`、`assets/raw/`、`work/nte_extract/`，未复制内容。上游写入：无。边界见 [docs/UPSTREAM.md](../UPSTREAM.md) §6。

### 上游基线更新（2026-11-12）

读取的规格路径：`assets/bundles/*/bundle.json`（13 个）、`units/*/meta.json`（27 个）、`docs/ENGINE.md`、`docs/spec/060-playback-format.md`；用 `tools/check_bundle.py` 对 13 个 bundle 做交接校验，只读摘要。

结果：13 bundles / 27 units / 740 frames / 116.6 MiB（122,238,300 B）；contract 2.0；全部 `public: true`；13/13 通过 checker。动画 160×90 / 30fps（6 段、315 个独特帧）；姿态 320×90/120、550×336/240 共 92 帧（1fps）；cutout 6 单元；chatbox 3 单元 18 帧。960×360 已取消，当前最大 550×336。所有 `source_commit` 为 null，`license` 为 `unlicensed`；前者影响可追溯，后者影响发布口径。

未读取帧像素；未读取 `persona/`、`assets/raw/`、`work/nte_extract/`；未写上游。上表的 960×360 行保留为 2026-11-10 的历史测量，不代表当前资产；550×336 尚无 ANSI 实测。

### 上游基线更新（2026-11-13）

上游已把 2026-11-12 的 13 束 / 27 单元 / 740 帧退出 git，收敛成
`assets/bundles/shot0-2026-11-13`：**19 单元 / 1,783 帧 / 139.6 MB /
契约 3.0 / transparency: none**，全部 160 宽、行数 54–97、30fps。
引擎 #12 已让 Rust 解析器接受 major 2 + 3；本 ADR 的 2026-11-12 基线保留为
历史测量，不再代表当前资产；L1 透明格编码已完成（#13）。

## 后果

正面：

- 零 GC、无运行时；静态 musl 二进制 381 KB，单文件可拷。
- 核心在 4K 画布上有约 9.6× 的 60 fps 余量，满足长期目标的方向。
- `cargo test` + `testdata` + 字节比较适合 #2 的严格解析与黄金测试。
- 构建与测试链路简单；#1 无第三方依赖。

负面 / 风险：

- 工具链实际占用约 863 MiB（rustup 用户级）；编译和静态 target 比 Go/C 多一步。
- 4K ANSI 是输出带宽瓶颈，不可能作为终端 60 fps 路径；后续表面必须换 transport 或压缩。
- #2 引入 `serde_json` 后要自己补严格性：未知字段、重复键、三态 `public`、整数/浮点区分。AC 不能只依赖 `deny_unknown_fields`。
- 2026-11-10 的上游尺寸是 3 单元 / 18 帧，最大 960×360 cells；2026-11-12 已变为 13 bundles / 27 units / 740 frames，最大 550×336，见「上游基线更新（2026-11-12）」。性能夹具按参数化 grid/frames 合成，不使用上游像素。

后续：

- **#2**：加 `serde` / `serde_json` / `sha2`；严格解析 + 多单元合成夹具（至少两单元，覆盖索引/排序/摘要）。
- **#3（已完成）**：真实 framebuffer 类型已复测 4K 60 fps（见「渲染核心 4K 复测」）；热路径用 `render_into` 复用缓冲。
- **#4（已完成）**：ANSI 半块适配器落地；160×90 稳态脏帧 ≤100 KiB、全帧 ≤256 KiB；2026-11-10 的 320/960 per-size 预算见「字节预算口径」。
- **#5（已完成）**：舞台 pane 分区落地；160×90 两栏、最小 1 格、960×360 / 1920×1080 大画布测试通过；见「舞台 pane 分区」。

## 验证命令汇总

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release --target x86_64-unknown-linux-musl
file target/x86_64-unknown-linux-musl/release/elymsprism
ldd target/x86_64-unknown-linux-musl/release/elymsprism
cargo bench --bench stack_probe
cargo bench --bench render_core
cargo bench --bench ansi_adapter
cargo run --example ansi_preview -- fixtures/bundle 0 4000
cargo run --example stage_preview -- fixtures/bundle 0 4000
cargo run --example stage_play -- fixtures/bundle 0 8
cargo run --example stage_demo -- 8
cargo run --example ansi_play -- <bundle-dir> 0 12
```
