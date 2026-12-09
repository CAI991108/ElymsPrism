## 改了什么

## 为什么

## 验证

- [ ] `python3 tools/check_bundle.py fixtures/bundle`
- [ ] `python3 tools/check_bundle.py fixtures/bundle-multi`
- [ ] `python3 tools/check_bundle.py fixtures/bundle-key`
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] `cargo test`
- [ ] 契约变更：major + `docs/UPSTREAM.md` 迁移说明 + schema / 检查器 / 夹具 / 解析器同步

## 边界

- [ ] 不含上游素材、录屏、音频、台词、设定文本或 `public: false` 内容
- [ ] 新增夹具是合成源

## 关联

Closes #
