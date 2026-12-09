# ElymsPrism — agent conventions

> 这份文件给所有在本仓工作的 agent。先读它，再读 README、docs/UPSTREAM.md、docs/CONTRACT.md。

## 1. 这是什么

帧缓冲运行时：**格 → 像素 → 表面**。不是终端模拟器。

v0 只做 L1：ANSI 半块 + 真彩（任何终端）。

## 2. 四条红线

1. 不做 VT 解析
2. 不做 PTY
3. 不做终端模拟器
4. 浏览器适配器放在最后一级

## 3. 内容边界（2026-11-30 修订；2026-12-09 补 README 头像例外）

- 本仓是 **ElymsPrism**，可以出现项目名 / 角色名 `Elyms`；不再要求「不认识任何角色」。
- 但**不放角色内容**：官方素材、录屏、贴图、音频、台词、设定文本、人格文本仍然不进本仓；
  测试夹具必须是合成源。
- **唯一例外**：`docs/readme/mark.svg` 是发起人原创的像素同人头像（非官方素材），
  只用于 README 门面；不随代码的 MIT 许可覆盖，版权与署名口径见 `docs/readme/README.md`。
- 内容只以**内容束目录**过界；不按上游目录结构写代码。
- public 是三态：true / false / null；发布路径**只接受 true**；null 与 false 一律拒绝。
- 引擎不读 URL、不连数据库、不跨仓拉内容。

## 4. 跨仓握手（唯一门）

| | 上游（实例） | 本仓（引擎） |
| --- | --- | --- |
| 仓库 | Project-Elyms（private 实例仓） | 本仓 |
| 单门 | docs/ENGINE.md | docs/UPSTREAM.md |
| 契约 | 消费 v2 | 定义 v2 |
| 依赖 | → 引擎（钉版本） | 不依赖上游 |

规则：

- **本仓只读 docs/UPSTREAM.md 与 docs/CONTRACT.md**；不要按上游目录结构写代码。上游读取边界见 docs/UPSTREAM.md §6。
- **上游默认只读规格**：`bundle.json` / `meta.json` / `docs/ENGINE.md` / 引擎相关 ADR 可读；帧字节、角色 / 素材内容、上游写入按任务授权。
- 契约任何字段增删 → **本仓升 major** → 在 docs/UPSTREAM.md 写迁移说明 → 上游更新 docs/ENGINE.md 的钉版本。
- **CI 不跨仓**：本仓只用 `fixtures/` 下的合成源夹具（`bundle` 3 帧；`bundle-multi` 2 单元 5 帧）；任何一边单独 clone 都能跑测试。
- 交接形态：上游 tools/funnel 产 bundle 目录 → 本仓 tools/check_bundle.py 校验 → 引擎消费。不传 URL/DB。
- 版本：上游钉引擎版本；引擎不依赖上游的任何东西。

## 5. 票序

| 票 | 内容 | 依赖 |
| --- | --- | --- |
| #1 | 决定引擎语言与栈（已定：Rust，ADR-0001） | 阻塞 #2–#5 |
| #2 | 契约 v2 严格解析器 + 黄金测试 | #1 |
| #3 | 渲染核心 (state, t) → framebuffer，纯函数 | #1 |
| #4 | ANSI 半块适配器（160×90 < 100 KB/帧） | #1 |
| #5 | 舞台 pane 分区（先不接输入） | #1 |

#1 的四条判定标准（不要在讨论中漂移）：

1. Arch 那台机器上一条命令构建（本机已装 Rust 1.99.1；Windows 无 cargo/rustc）
2. 单帧 160×90 的 ANSI 编码在 1 ms 量级（12 fps 只占 1% CPU）
3. 能出单个静态二进制
4. 确定性黄金测试好写（同样输入 → 同样字节）

选型已定：**Rust 1.99.1**，见 [docs/adr/0001-stack.md](docs/adr/0001-stack.md)。Go / Zig / C 已评估并排除；不再重开选型。

性能标准不只 160×90：L1 是 160×90，核心长期目标是 **4K / 60 fps**，两者分开验收；见 ADR 的「性能信封」。

## 6. 机器

- 引擎主开发机：**Arch**（当前是 Omarchy / Arch-like）。
- 当前工具链：Rust 1.99.1（rustup，含 musl target）已安装；go / zig 未安装。
- Windows 不负责引擎构建；Windows 负责内容（录屏、重绘、素材）。
- 当前工作区：~/项目/ElymsPrism；上游工作区：~/项目/Project-Elyms。

## 7. 工程纪律

1. **先写文件 + commit，再回复**；回复里不出现「下面执行」；收尾跑 git status --short。
2. 小步提交；契约、夹具、检查器同步改。
3. `python3 tools/check_bundle.py fixtures/bundle`、`python3 tools/check_bundle.py fixtures/bundle-multi` 与 `cargo test` 必须通过。
4. 不新增 v2 之外的字段；不静默回退；错误信息要指出**具体哪一处**。
5. 素材不进 git；src/ 已按 #1 的 Rust 栈落地（#2–#5 在此扩展）。
6. 不把「看过」当「采纳」；不把「提议」当「已定」。

## 8. 交接回上游

- 契约变更：本仓升 major + UPSTREAM 迁移说明 → 上游 ENGINE.md 钉版本。
- 引擎发布：先出单静态二进制 + 黄金测试；上游按版本号钉。
- 上游给内容：bundle 目录；本仓只校验，不猜。

## Agent skills

### Issue tracker

GitHub Issues in this repository, via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Five canonical triage roles, with the default label strings. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context — one shared `GLOSSARY.md` at the repo root and ADRs in `docs/adr/`. See `docs/agents/domain.md`.
