# 贡献指南

面向人类贡献者的入口。给 agent 的完整约定在 [AGENTS.md](AGENTS.md)，两者冲突时以 AGENTS.md 为准。

## 先读

1. [README.md](README.md)：这个仓做什么、不做什么。
2. [docs/CONTRACT.md](docs/CONTRACT.md)：内容束 v3；与上游之间唯一的接口。
3. [docs/UPSTREAM.md](docs/UPSTREAM.md)：上游边界；本仓不依赖私有实例仓。
4. [AGENTS.md](AGENTS.md)：四条红线、票序与工程纪律。

## 分支与 PR

`main` 有分支保护：**任何改动（文档、代码、夹具都算）都必须走 PR**，并由 [CODEOWNERS](.github/CODEOWNERS) 里的 Code Owner review 后合并。

```bash
git switch -c docs/<short-name>   # 或 fix/…、feat/…、test/…
# …改动…
git add -A && git commit -m "docs: …"
git push -u origin HEAD
```

然后在 GitHub 开 PR，等 review。**禁止自开自合**，也不要用 `--admin` 绕过保护；拿不到 approve 时把 PR 开好、写清现状，停下等发起人。

## 提交什么

| 可以进 git | 不进 git |
| --- | --- |
| `src/`、`tests/`、`benches/`、`examples/` 的代码 | `target/`、生成的二进制与构建产物 |
| `docs/`、`schema/`、`tools/` 的文档与脚本 | 上游素材、录屏、贴图、音频、台词、设定文本 |
| `fixtures/` 下的**合成源**夹具 | 任何 `public: false` 的内容 |
| 根目录配置、`.github/` 模板 | `.env`、密钥、本机路径 |

- 内容边界：本仓知道 `Elyms` 这个名字，但**不分发她的内容**。细则见 [docs/UPSTREAM.md](docs/UPSTREAM.md) §3。
- 夹具必须是合成源；新增夹具要同步更新 `tools/check_bundle.py`（如涉及校验规则）与 CI。
- 契约字段增删 → **本仓升 major** → 在 `docs/UPSTREAM.md` 写迁移说明 → schema / 检查器 / 夹具 / Rust 解析器一起改。不要只改一边。

## 收工检查

```bash
python3 tools/check_bundle.py fixtures/bundle
python3 tools/check_bundle.py fixtures/bundle-multi
python3 tools/check_bundle.py fixtures/bundle-key
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release --target x86_64-unknown-linux-musl
git status --short
```

CI 另跑两条负向检查（篡改帧必须被拒绝；v3 缺 `transparency` 必须被拒绝），并 diff Python 检查器与 Rust CLI 的摘要输出。

## 提交信息

沿用现有风格：`area: 说明`。`area` 用 `docs`、`fix`、`test`、`chore`、`contract`、`bundle`、`render`、`adapter`、`stage`、`playback`、`ci` 之一。一个提交只做一件事；README、契约与夹具的改动分开提交。

## 许可

贡献按 [MIT](LICENSE) 授权；提交即表示你有权按 MIT 提供这些代码或文档。
