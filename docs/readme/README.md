# docs/readme —— README 视觉资产

本目录只放根 README 的说明图与重建源；正文文档在 [docs/](../)。

| 文件 | 尺寸 / 体积 | 来源 | 说明 |
| --- | --- | --- | --- |
| `mark.png` | 768×652 / 约 44 KB | 发起人原创 Y 精灵截图（原图不进 git）；裁切 + 像素网格重采样 | 384×326 网格 / 96 色 / 2× 最近邻 / 40px 圆角；银白发、蓝眼、青色 Y 发夹、白领结、云翼、紫色背景 |

## 重建

原图是发起人原创的 Y 精灵截图，未进 git；重建需要原图。核心步骤：

```bash
# 1. 裁切 + 像素网格重采样 + 2× 最近邻
magick <source> -crop 1230x1046+80+0 +repage \
  -filter Box -resize 384x326 -colors 96 -dither none \
  -filter point -resize 768x652! /tmp/mark-exact.png

# 2. 40px 圆角
magick -size 768x652 xc:none -fill white \
  -draw "roundrectangle 0,0,767,651,40,40" /tmp/mark-mask.png
magick /tmp/mark-exact.png /tmp/mark-mask.png \
  -compose CopyOpacity -composite docs/readme/mark.png
```

## 口径

- 图标是**发起人原创 Y 精灵截图的裁切与像素网格重采样**，不是官方素材；原图不进 git。
- 角色 / 原作版权归原权利方；图标不随本仓 MIT 代码许可覆盖，如要再利用请先联系发起人。
- 这是 [AGENTS.md](../../AGENTS.md) §3 的**唯一例外**，只用于 README 门面；其他角色内容仍不进本仓。
- 不引用本机路径；重建命令只写 `<source>` 占位。
- 单文件 < 2 MB；新增说明图必须在这里登记来源与重建方式。
- 这个目录可以随本仓公开，不依赖上游实例仓。
