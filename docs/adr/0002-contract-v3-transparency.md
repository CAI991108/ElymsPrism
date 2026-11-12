# ADR-0002：契约 v3 —— 透明口径

- 状态：**Accepted**
- 日期：2026-11-12
- 关联：引擎 [#10](https://github.com/CAI991108/ElymsPrism/issues/10)（契约 v3 候选 / 升级口径）；上游 `docs/spec/060-playback-format.md` §2
- 决策者：CAI991108（确认：按 C，升 major，schema / 检查器 / 夹具 / 两边文档一起改）

## 背景

L1 已经能播真实内容，但「透明」在这条链路里**没有任何一层真正拥有它**：

| 层 | 现状 |
| --- | --- |
| 契约 v2 | RGB PPM，无 alpha；没有透明字段。cutout 单元把透明背景写成洋红键 `#FF00FF` |
| 引擎 L1 | 只做「`fg == bg` 的均匀格发空格」，SGR 仍发该格颜色 —— 洋红格还是洋红；没有键色、没有 alpha、没有 CLI 选项 |
| 生成端 | `import_pose.py` 把 alpha 预合成到终端背景色 `#1E1E2E`，靠 foot `alpha-mode=matching` 把等于终端背景色的格渲染成半透明 |
| 预览 | `tools/preview` 做键色合成，不经过引擎 |

后果：**「透明」靠生成端猜对终端背景色**。换主题、换 alpha、换终端、换 L2 都要重出素材；透明信息一旦预合成就不可逆。真实需求已经出现（6 个 cutout 单元、Shot 0 的桌面原生方向），验收口径是**跨主题 / 跨 alpha / 跨 L2 都正确**。

## 决策

契约升 **v3.0**：`units/<slug>/meta.json` 增加**必有**字段 `transparency`。

```json
{ "mode": "none" }
{ "mode": "key", "color": "#FF00FF" }
```

- 键集精确：`none` 只有 `mode`；`key` 有 `mode` + `color`（大写 `#[0-9A-F]{6}`）。
- 匹配**精确相等**，不做 fuzz / 近似色 / alpha 混合。软边在生成端先阈值化；真正的 alpha 通道留给以后的 major。
- 索引（`bundle.json`）**不带**透明：透明是像素数据的属性，属于 meta，不是筛选/发布决策。
- 帧字节、摘要算法、索引字段都不变 → 单元与整束摘要不变；生成端只需改 meta 和两处 `version`。
- `bundle.version` 必须与每个 `meta.version` 完全相同（新增严格性规则）。
- 支持窗口：引擎与检查器同时接受 major **2 和 3**；v2 视为「没有透明」，v3 必须声明。

**表面语义（规范写进 CONTRACT §4.1）：**

| 上半 | 下半 | L1 输出 | 前景 | 背景 |
| --- | --- | --- | --- | --- |
| 透明 | 透明 | 空格 | 不发光 | `SGR 49`（终端默认背景） |
| 透明 | 不透明 | `▄` U+2584 | 下半颜色 | `SGR 49` |
| 不透明 | 透明 | `▀` U+2580 | 上半颜色 | `SGR 49` |
| 不透明 | 不透明 | `▀` U+2580 | 上半颜色 | 下半颜色 |

L2：透明像素 → `alpha = 0`，其余 → `alpha = 255`（硬边）。任何表面都不得把透明像素画成某个具体颜色，引擎也不得猜终端背景色。

## 已排除的选项

- **A 生成端预合成（现状）**：零引擎/契约改动，今天就能录；但透明信息不可逆，换主题 / 终端 / alpha / L2 都要重出素材。作为**交付手段**保留到 v3 实现完成，不作为契约能力。
- **B 引擎约定（`--key` 开关，契约不动）**：立刻能播 cutout；但约定在契约外，每个 host 必须传对参数，键色出现在别的单元就会误伤，且「唯一接口」被绕开。
- **真 alpha 通道（PPM 换 PNG / 新增 alpha 编码）**：画质最好，但要换帧编码、改摘要与全部夹具，代价最大；等 L2 真实需要再做。

## 后果

正面：

- 透明有唯一归属：**内容声明（meta）→ 引擎按表面实现（L1 `SGR 49` / L2 alpha）→ 终端只提供 alpha 能力**。
- 跨主题：透明格发终端默认背景，主题与 alpha 由终端决定。
- L2 / L3 直接复用同一份声明，不需要重新出帧。
- 为 v3 的其余候选（图层、锚点）留出同一条升级路径。

代价 / 风险：

- 一次 major 升级：schema、检查器、夹具、两边文档、生成端全部要动。
- 引擎实现前，仓库里会有一段「契约 v3 + 检查器支持 v3、但 Rust 解析器只认 v2」的窗口（协议先于实现）。期间 v3 夹具只由 Python 检查器验证。
- 键色是硬边；边缘质量要等真 alpha。

## 交付顺序（协议先于实现）

1. **本 ADR + CONTRACT v3 + schema + 检查器 + `fixtures/bundle-key`**（本次，Windows）。
2. **引擎实现**（Arch）：Rust 解析器接受 major 2/3、`transparency` 严格校验；L1 适配器四种半块情形 + `SGR 49`；v3 夹具进黄金/拒绝测试与 CI parity。
3. **生成端**（上游）：`funnel` / `gen` / `habit` / `import_pose` 输出 v3；27 个单元重出 meta（帧字节不变，摘要不变）；导入器改用键色而不是预合成背景。

## 证据

- 上游当前基线：13 bundles / 27 units / 740 帧；其中 6 个 160×90 键色 cutout 单元（315 帧），`public: true`，`license: unlicensed`。
- Shot 0 方向：桌面原生（终端 alpha=0.65 + blur）；预合成路径已验证可用，但绑死 `#1E1E2E`。
- 引擎 L1 现有规则（`910124c`）：`fg == bg` → 空格，SGR 用该格颜色 —— 不改变颜色，因此不构成透明。

## 上游只读审计（2026-11-12）

读取的规格路径：`assets/bundles/*/bundle.json`（13）、`units/*/meta.json`（27）、`docs/ENGINE.md`、`docs/spec/060-playback-format.md`、`docs/health/HEALTH-2026-11-12.md`、`tools/shot0/import_pose.py`、`tools/shot0/RAW-CUT.md`；用 `tools/check_bundle.py` 对 13 个 bundle 做交接校验（只读摘要）。未读取帧像素；未读取 `persona/`、`assets/raw/`、`work/nte_extract/`；未写上游内容。边界见 [docs/UPSTREAM.md](../UPSTREAM.md) §7。
