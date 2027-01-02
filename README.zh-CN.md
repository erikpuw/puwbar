<p align="center">
  <img src="assets/puwbar.png" width="96" alt="PuwBar 图标">
</p>

<h1 align="center">PuwBar</h1>

<p align="center"><b>Windows 11 的玻璃任务栏。</b></p>

<p align="center">
  把 Windows 任务栏变成悬浮的玻璃，开始菜单、快速设置和各种菜单也随之统一。<br>
  免费开源，安装程序不到 1 MB。
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.vi.md">Tiếng Việt</a> · <b>简体中文</b> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.th.md">ไทย</a> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.ru.md">Русский</a> · <a href="README.fr.md">Français</a> · <a href="https://github.com/erikpuw/puwbar/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwbar?label=%E6%9C%80%E6%96%B0%E7%89%88%E6%9C%AC" alt="最新版本" valign="middle"></a></p>

<p align="center"><img src="assets/readme/tour.webp" width="100%" alt="两个桌面并排，左侧为 Liquid Glass，右侧关闭玻璃：页面在任务栏后方滚动，随后打开快速设置和日历"></p>

<p align="center"><sub>同一个任务栏，两种外观：左侧是 <b>Liquid Glass</b>，右侧关闭玻璃（<b>Windows 11</b> 样式）。可在<b>设置 → 外观</b>中切换。</sub></p>

> **请只从作者的发布页下载。** PuwBar 仅在 [github.com/erikpuw/puwbar](https://github.com/erikpuw/puwbar) 发布，其他网站上的副本可能已被篡改。

[安装](#安装) · [玻璃](#玻璃) · [七种样式](#七种样式) · [统一的玻璃效果](#统一的玻璃效果) · [系统托盘](#系统托盘) · [小组件](#小组件) · [须知](#须知) · [构建](#构建)

## 安装

1. 从[最新版本](https://github.com/erikpuw/puwbar/releases/latest)下载 `puwbar-setup-v*-x64.exe` 并运行。
2. 点击系统托盘中的 PuwBar 图标，打开**设置**。

需要 Windows 11 (x64)。如果你正在使用美化任务栏的 Windhawk 模组，请先将其关闭，否则两者会冲突。

## 玻璃

默认样式**悬浮毛玻璃**会模糊任务栏后方的内容。**Liquid Glass** 还会像透镜一样让边缘处的背景弯曲，指针靠近时边框会亮起，点击时会泛起波纹。玻璃越宽看起来越厚，边框上的高光会随后方画面和移动改变方向。在 Windows 中关闭透明效果后，Liquid Glass 会变为纯色。

<p align="center"><img src="assets/readme/glass.webp" width="100%" alt="任务栏特写：一条深绿色带在左侧毛玻璃下变得柔和，在右侧 Liquid Glass 的边缘处弯曲"></p>

任务栏和菜单可以分别设置暗度、模糊度和颜色模式（跟随系统、浅色或深色）。

## 七种样式

在**设置 → 外观**中选择，立即生效。

<table>
<tr>
<td colspan="2" valign="top"><img src="assets/readme/style-liquid-glass.webp" width="100%" alt="Liquid Glass 样式"><br><b>Liquid Glass</b><br>边缘会弯曲背景并映出背景的颜色。仅在主显示器上显示，部分录屏软件无法录到。</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-frosted.webp" alt="悬浮毛玻璃样式"><br><b>悬浮毛玻璃（默认）</b><br>轻度模糊，带柔和阴影和淡淡光泽。</td>
<td width="50%" valign="top"><img src="assets/readme/style-clear.webp" alt="透明玻璃样式"><br><b>透明玻璃</b><br>背景保持清晰，外加一圈玻璃边框。</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-flat.webp" alt="平面毛玻璃样式"><br><b>平面毛玻璃</b><br>模糊，细边框，细阴影。</td>
<td width="50%" valign="top"><img src="assets/readme/style-reflection.webp" alt="倒影样式"><br><b>倒影</b><br>无背景、无边框，图标下方带倒影。</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-transparent.webp" alt="完全透明样式"><br><b>完全透明</b><br>原生任务栏，去除背景和分隔线。</td>
<td width="50%" valign="top"><img src="assets/readme/style-windows-11.webp" alt="Windows 11 样式"><br><b>Windows 11</b><br>无玻璃，使用 Windows 的颜色，带圆角。</td>
</tr>
</table>

## 统一的玻璃效果

菜单和面板也可以使用毛玻璃，可在**设置 → 玻璃界面**中逐项开启或关闭。

<table>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-start.webp" alt="玻璃效果的开始菜单"><br><b>开始菜单</b>和搜索</td>
<td width="50%" valign="top"><img src="assets/readme/glass-quick-settings.webp" alt="玻璃效果的快速设置"><br><b>快速设置</b></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-calendar.webp" alt="玻璃效果的日历"><br><b>通知</b>和<b>日历</b></td>
<td width="50%" valign="top"><img src="assets/readme/glass-jump-list.webp" alt="玻璃效果的跳转列表"><br><b>跳转列表</b>、右键菜单、工具提示和窗口预览</td>
</tr>
</table>

## 系统托盘

可以将托盘并入任务栏，也可以拆分成组，或者两者同时使用。

<p align="center"><img src="assets/readme/tray.webp" width="100%" alt="上：应用和托盘合并为一条。下：同一条拆分成组"></p>

<p align="center"><sub>上：合并。下：合并并拆分。</sub></p>

## 小组件

在任务栏旁实时查看 CPU、内存、网络、显卡和各磁盘的可用空间。点击 CPU、内存、网络或显卡可打开详情弹窗，关闭后自动释放内存。

<p align="center"><img src="assets/readme/widgets.webp" width="100%" alt="任务栏小组件与上方打开的 Liquid Glass CPU 详情弹窗"></p>

<p align="center"><sub>圆形圆环样式与 Liquid Glass 风格的 CPU 详情弹窗。</sub></p>

<p align="center"><img src="assets/readme/widgets-styles.webp" width="100%" alt="四种精简小组件样式：圆形圆环、方形圆环、方形数字、圆形数字"></p>

<p align="center"><sub>从上到下：圆形圆环、方形圆环、方形数字、圆形数字。在<b>设置 → 小组件</b>中关闭精简界面即可切回旧版横排文字。</sub></p>

## 须知

| | |
|---|---|
| **轻量** | 内存占用很低，空闲时几乎不占用 CPU。 |
| **Windows 功能** | 托盘图标、隐藏图标、右键菜单、开始菜单和窗口预览均照常使用。 |
| **位置** | 跟随 Windows 设置，可位于屏幕任意一侧，靠左或居中对齐。 |
| **小组件** | 在任务栏旁的玻璃胶囊上显示处理器、内存、网络和显卡的使用情况，以及每个磁盘的可用空间。每项各用一个胶囊。默认关闭。可在**设置 → 小组件**中分别开启。任务栏空间不足时，胶囊会逐个隐藏。任务栏位于屏幕左右两侧时也会隐藏。 |
| **语言** | 越南语、英语、简体中文、日语、韩语、泰语、西班牙语、葡萄牙语、德语、俄语和法语。全新安装时使用 Windows 的显示语言，可在**设置 → 系统**中切换。 |
| **开机时启动** | 会请求一次管理员权限，以便在登录时立即启动。如果拒绝，仍会自动启动，只是稍晚一些。 |
| **退出** | 右键点击托盘图标，选择**退出 PuwBar**，即可恢复默认任务栏。如果点不到图标，请按 `Ctrl+Alt+Shift+X`。 |
| **自动恢复** | 如果 PuwBar 崩溃，默认任务栏会恢复，PuwBar 也会自动重新启动。如果在启动后一分钟内崩溃，则不会自动重启。 |
| **卸载** | 在 Windows 设置中打开**已安装的应用**，然后卸载 PuwBar。 |

PuwBar 运行时在 Windows 资源管理器内部工作，不会替换任何 Windows 文件。

## 构建

需要 Windows 11 (x64)、Rust stable、MSVC Build Tools 和 Windows SDK `10.0.26100.0` 或更高版本。

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

安装程序会生成到 `dist\puwbar-setup-v<version>-x64.exe`。

## 贡献者

感谢所有为 PuwBar 做出贡献的朋友。

<a href="https://github.com/erikpuw/puwbar/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=erikpuw/puwbar" alt="Contributors" />
</a>

## 支持作者

如果你喜欢 PuwBar，可以请我喝杯咖啡：[paypal.me/erikpuw](https://paypal.me/erikpuw)。

## 许可证

[MIT](LICENSE)

<sub>图片为使用示例图标的示意图，你的应用仍会保留各自的图标。</sub>
