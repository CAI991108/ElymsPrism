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

v0 还没开工。仓库里已有的东西是**契约**与它的合规夹具：

| 路径 | 是什么 |
| --- | --- |
| docs/CONTRACT.md | 内容束 v2 —— 与上游仓库之间**唯一**的接口 |
| docs/UPSTREAM.md | 唯一一扇通向上游的门 |
| schema/bundle.schema.json | 契约的机器可读版 |
| fixtures/bundle/ | 一个 3 帧的合成夹具，CI 用 |
| tools/check_bundle.py | 契约的一致性检查器（纯标准库） |
| src/ | **空**：语言与栈未定 |

```
python tools/check_bundle.py fixtures/bundle
```

## 内容从哪来

上游是 [Project Elyms](https://github.com/CAI991108/Project-Elyms)：人格、资产、片子、决定都在那边。
**那边没有的东西**：本仓不认识曳尔沐，不需要也不允许出现她的名字、台词、设定或资产。

素材不进 git，所以 clone 本仓看不到任何内容 —— 这是设计。取内容走 [docs/UPSTREAM.md](docs/UPSTREAM.md)。

## 许可

MIT，见 [LICENSE](LICENSE)。
