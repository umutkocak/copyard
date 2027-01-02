<div align="center">

<img src="../../crates/copyard/assets/app/copyard-256.png" width="112" alt="Copyard 的标志：一只装着剪贴项的牛仔布口袋">

# Copyard

**电脑和手机上的剪贴板管理器，自带本地 AI、MCP 服务器和截图工具。**<br>
免费开源，支持 Windows、macOS、Linux 和 Android。

<!-- badges -->
[![版本](https://img.shields.io/github/v/release/umutkocak/copyard?style=for-the-badge&logo=github&label=version&color=2B5FD4)](https://github.com/umutkocak/copyard/releases/latest)
[![许可证](https://img.shields.io/github/license/umutkocak/copyard?style=for-the-badge&logo=opensourceinitiative&logoColor=white&color=5B9A1F)](../../LICENSE)
[![测试](https://img.shields.io/github/actions/workflow/status/umutkocak/copyard/ci.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=tests)](https://github.com/umutkocak/copyard/actions/workflows/ci.yml)
[![网站](https://img.shields.io/badge/website-copyard-1E3F9A?style=for-the-badge&logo=googlechrome&logoColor=white)](https://umutkocak.github.io/copyard/)
[![欢迎提交 pull request](https://img.shields.io/badge/PRs-welcome-F8694A?style=for-the-badge&logo=github)](../../CONTRIBUTING.md)

![Claude](https://img.shields.io/badge/Claude-F0D9B5?logo=claude&logoColor=D97757)
![Codex](https://img.shields.io/badge/Codex-10A37F)
![Cursor](https://img.shields.io/badge/Cursor-111111?logo=cursor&logoColor=white)
![MCP](https://img.shields.io/badge/MCP-5A4FCF?logo=modelcontextprotocol&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-B7410E?logo=rust&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-0078D4?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0iI2ZmZiI%2BPHBhdGggZD0iTTEgMWgxMC40djEwLjRIMXpNMTIuNiAxSDIzdjEwLjRIMTIuNnpNMSAxMi42aDEwLjRWMjNIMXpNMTIuNiAxMi42SDIzVjIzSDEyLjZ6Ii8%2BPC9zdmc%2B)
![macOS](https://img.shields.io/badge/macOS-555555?logo=apple&logoColor=white)
![Linux](https://img.shields.io/badge/Linux-F0B000?logo=linux&logoColor=black)
![Android](https://img.shields.io/badge/Android-3DDC84?logo=android&logoColor=black)
<!-- /badges -->

[<img src="../../docs/images/get-windows.svg" height="48" alt="下载 Windows 版">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe)
[<img src="../../docs/images/get-macos.svg" height="48" alt="下载 macOS 版">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg)
[<img src="../../docs/images/get-linux.svg" height="48" alt="下载 Linux 版">](#download)
[<img src="../../docs/images/get-android.svg" height="48" alt="下载 Android 版">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk)

🌐 [网站](https://umutkocak.github.io/copyard/) · 📦 [所有下载](#download) · ✨ [更新内容](../../CHANGELOG.md) · 🔒 [隐私](../../docs/privacy.md)

<!-- languages -->
[English](../../README.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Português](README.pt-BR.md) · [Türkçe](README.tr.md) · **简体中文**
<!-- /languages -->

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/tour-dark-still.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/tour-light-still.webp">
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/tour-dark.webp">
  <img src="../../docs/images/tour-light.webp" width="900" alt="Copyard 的面板。点击一下，就把复制的菜谱移到 Copyard 推荐的文件夹中。然后输入“links from yesterday”（昨天的链接），列表显示两个链接。">
</picture>

</div>

Copyard 是一款免费开源的剪贴板管理器和截图工具，支持 Windows、macOS、Linux 和 Android。它会保存你复制的所有内容，只要描述一下就能再次找到。你电脑上的小型 AI 会为新剪贴项推荐文件夹；如果你允许，Claude、Codex 和 Cursor 还能通过 MCP 搜索你的剪贴项。没有账号，也没有云端。在一台设备上复制的内容，片刻之后就会出现在其他设备上。

像平常一样复制。按 <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>V</kbd>（在 Mac 上是 <kbd>⌘</kbd>+<kbd>⇧</kbd>+<kbd>V</kbd>），选择一个剪贴项，Copyard 就会把它粘贴到你刚才使用的应用中。按下快捷键后，面板大约 12 毫秒就会出现，即使有 100,000 个剪贴项也是如此（[测量方法](#speed)）。Copyard 用 Rust 编写，直接用显卡绘制窗口，不使用 Web 视图。

## 所有设备上的剪贴项保持一致

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/devices-dark.webp">
    <img src="../../docs/images/devices-light.webp" width="900" alt="电脑和手机上的剪贴项并排显示，内容完全相同：一个链接、一段代码、一种绿色、一张日落图片和一条消息。">
  </picture>
</p>

- **在一台上复制，在另一台上粘贴。** 只需连接一次电脑和 Android 手机：扫描二维码，或比较两边显示的数字。在一台设备上复制的内容，片刻后就会带着文件夹、固定状态和名称出现在其他设备上。
- **直接且加密。** 设备之间无需账户即可通信，中间的任何人都无法读取剪贴项。它们在你的网络中互相找到。开启“随处连接”后，[iroh](https://www.iroh.computer) 项目的服务器会在你外出时帮助它们建立连接，同样看不到任何剪贴项。
- 密码、密钥和复制的文件留在原处。删除的内容会在所有设备上删除。

## Android 应用和键盘

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/cards-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/cards-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/cards-dark.webp">
    <img src="../../docs/images/cards-light.webp" width="410" alt="手机上的剪贴项，先以卡片显示，再以每行一项的列表显示。">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/swipe-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/swipe-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/swipe-dark.webp">
    <img src="../../docs/images/swipe-light.webp" width="410" alt="有人在键盘字母上滑动，写出 “Sounds great see you at eight”。">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/translate-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/translate-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/translate-dark.webp">
    <img src="../../docs/images/translate-light.webp" width="410" alt="有人用英语输入 “We are at the station”，聊天中出现的是西班牙语。">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/looks-dark.webp">
    <img src="../../docs/images/looks-light.webp" width="410" alt="键盘的四种外观，颜色各不相同。">
  </picture>
</p>

- **剪贴项一目了然，** 可以显示为卡片或列表。在任何地方都能通过“分享”或选中文本来保存。开启后，截图也会自动成为剪贴项。
- **键盘里就有你的剪贴项。** 轻点一下即可放入任何应用，多个剪贴项还能依次填入表单。刚刚复制的内容就在按键上方等着你。
- **它也能打字。** 在字母上滑动、让它补全单词，或者直接说话。它认识六种语言，可同时使用两种，并会学习你常用的词。
- **边输入边翻译，** 支持 19 种语言，无需联网。
- **外观随你喜欢：** 壁纸的颜色、单色、渐变，或你自己的图片。高度、数字行和位置都由你决定。
- **GIF 和贴纸** 来自 [KLIPY](https://klipy.com)，使用你自己的免费密钥。
- **你输入的内容留在手机上。** 另外还有小部件，以及用指纹或面容解锁的应用锁。
- Android 只允许前台应用和所选键盘读取剪贴板，因此其他复制内容会在你打开 Copyard 或它的键盘时到达。

## 描述一下，就能找到剪贴项

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/ask-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/ask-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/ask-dark.webp">
    <img src="../../docs/images/ask-light.webp" width="410" alt="“links from yesterday”（昨天的链接）让列表中只剩两个链接，“pictures from Chrome”（Chrome 的图片）只剩唯一一张来自 Chrome 的图片。">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/meaning-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/meaning-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/meaning-dark.webp">
    <img src="../../docs/images/meaning-light.webp" width="410" alt="没有剪贴项包含“vacation”（旅行）这个词，但搜索找到了写着“Holiday in Lisbon”（里斯本假期）的剪贴项。">
  </picture>
</p>

- **说出你记得的**：“links from yesterday”（昨天的链接）、“screenshots from Chrome last week”（上周 Chrome 的截图）、“code from 3 days ago”（3 天前的代码）。Copyard 能理解英语和土耳其语，列表会随着你的输入更新。
- **按意思搜索**：“vacation”（旅行）能找到关于假期的笔记，“car”（汽车）能找到关于车辆的笔记。此功能离线可用，需要一份词表，可在设置中获取（10 MB）。
- **搜索图片中的文字**：图片里的文字也能被找到，支持 Windows 和 macOS。
- 重音符号、大小写和输入错误都不会妨碍搜索。
- <kbd>Alt</kbd>+<kbd>Enter</kbd> 显示同一时间前后你还复制了什么。
- `type:image in:work since:7d` 则可以精确表达。

## 会学习的文件夹，AI 就在你的电脑上

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/folders-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/folders-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/folders-dark.webp">
    <img src="../../docs/images/folders-light.webp" width="410" alt="两个剪贴项放入“Lisbon”（里斯本）文件夹。下一个合适的剪贴项会附带对这个文件夹的推荐，点击一下即可接受。">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/island-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/island-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/island-dark.webp">
    <img src="../../docs/images/island-light.webp" width="410" alt="复制之后，屏幕顶部的小提示推荐“Lisbon”（里斯本）文件夹，点击一下就能把剪贴项放进去。之后，它会显示接下来粘贴哪个剪贴项。">
  </picture>
</p>

- **分组自动形成**。从第一次复制开始，Copyard 就能看出剪贴项是关于什么的，并在面板中列出分组：代码、AI 提示词、购物、财务、旅行、菜谱等等。你什么都不用做。与这些分组都不太合适的剪贴项会留在原处。
- **它向你学习**。把几个剪贴项放入一个文件夹，Copyard 就会为下一个合适的剪贴项推荐这个文件夹：在列表中，或在屏幕顶部的小提示中。点击一下即可接受。
- **一切留在你身边**。这些功能依据的是剪贴项的文字、来源应用和网站。它不是聊天机器人，也不是大语言模型，不会为此让任何内容离开你的电脑。
- **规则**无需询问即可归类：来自某个应用、某个网站或包含某个词的所有内容。
- 文件夹里可以再放文件夹。固定、名称和备注让重要的剪贴项随手可得，删除、移动或固定之后也可以撤销。

## 按你的方式粘贴

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/form-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/form-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/form-dark.webp">
    <img src="../../docs/images/form-light.webp" width="410" alt="一个包含姓名、邮箱地址和电话号码的剪贴项填好了一张表单。每按一次 Ctrl+V，就把下一行粘贴到下一个输入框。">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/stack-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/stack-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/stack-dark.webp">
    <img src="../../docs/images/stack-light.webp" width="410" alt="依次复制三行内容，然后用 Ctrl+V 按相同顺序粘贴到笔记中。">
  </picture>
</p>

- **复制一次，填好表单**。在有多行或多个单元格的剪贴项上按 <kbd>Ctrl</kbd>+<kbd>Enter</kbd>，之后每按一次 <kbd>Ctrl</kbd>+<kbd>V</kbd> 就会粘贴下一项。
- **先收集，再粘贴**。复制多项内容，不用来回切换，再按相同顺序粘贴。
- **粘贴时顺便修改**：去掉格式、转为大写、给行排序、整理成工整的 JSON，或去掉链接中的跟踪代码。
- 把剪贴项拖到其他应用中，或者在拒绝粘贴的地方让 Copyard 替你输入（Windows）。

喜欢小一点的？除了宽大的面板，还有一个在指针旁打开的菜单。按数字键即可粘贴剪贴项，文件夹会在旁边展开。<kbd>Ctrl</kbd>+<kbd>B</kbd> 在两者之间切换。

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/menu-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/menu-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/menu-dark.webp">
    <img src="../../docs/images/menu-light.webp" width="640" alt="Copyard 的小菜单：九个带编号的剪贴项，下面是文件夹。一张复制的图片被放大显示，然后“Work”（工作）文件夹在菜单旁展开。">
  </picture>
</p>

## 截图，以及其中的文字

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/screenshot-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/screenshot-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/screenshot-dark.webp">
    <img src="../../docs/images/screenshot-light.webp" width="830" alt="有人选择屏幕的一部分，模糊卡号，画一个指向预订编号的箭头，并在旁边写上“Needed at the gate”（登机口需要）。">
  </picture>
</p>

- **选择一个窗口或屏幕的一部分**，在上面画箭头、边框、文字和编号，并模糊不该让人看到的内容。然后复制或保存。支持 Windows 和使用 X11 的 Linux。
- **复制无法选中的文字**（OCR）：在视频、照片或扫描页面中框住它们（Windows）。
- **放在眼前**：截图或剪贴项可以留在屏幕上，置于所有窗口之上，方便你边看边工作。

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/words-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/words-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/words-dark.webp">
    <img src="../../docs/images/words-light.webp" width="410" alt="有人在视频中框住一块路牌，Copyard 读出了上面的文字。">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/keep-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/keep-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/keep-dark.webp">
    <img src="../../docs/images/keep-light.webp" width="410" alt="复制的预订编号以小卡片的形式停留在其他窗口上方，同时有人把它输入到表单中。">
  </picture>
</p>

## 面向 Claude、Codex 和 Cursor 的 MCP 服务器

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/assistants-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/assistants-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/assistants-dark.webp">
    <img src="../../docs/images/assistants-light.webp" width="410" alt="有人问助手“When do we land, and where do I sit?”（我们几点落地？我坐在哪里？）。它查看了唯一可以读取的“Lisbon”（里斯本）文件夹，然后作答。">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/terminal-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/terminal-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/terminal-dark.webp">
    <img src="../../docs/images/terminal-light.webp" width="410" alt="在终端中，“copyard search lisbon”列出三个剪贴项，“copyard copy 18”把其中一个放回剪贴板。">
  </picture>
</p>

Copyard 支持 [Model Context Protocol](https://modelcontextprotocol.io)，因此助手可以在你的剪贴项中查找内容，或保存新的剪贴项。试着问 Claude：“我星期一复制的那个地址”。

- 此功能默认关闭，需要你允许才会开启。助手能看到哪些文件夹，由你选择。
- 它们绝不会得到密码、密钥，或来自你排除的应用的剪贴项。
- 设置中会列出每个助手搜索和读取了什么。请记住，助手通常会把读取的内容发送给运营它的公司。

设置中有连接 Claude Code、Claude Desktop、Codex 和 Cursor 所需的配置内容。在终端中，`copyard mcp --setup claude-code` 会把它们打印出来。

## 终端里的剪贴板历史记录

```sh
copyard search links from yesterday
copyard search in:work type:link --json
git diff | copyard add
copyard copy 42
```

每条命令都可以为你输出纯文本，或为脚本输出 JSON。`copyard help` 解释所有命令，`copyard guide` 展示这个应用能做什么。

## 为你的屏幕而设计

<p align="center">
  <img src="../../docs/images/glass.webp" width="830" alt="Copyard 的面板位于两个窗口之上。在玻璃边缘，后面的文字被弯折并翻转。">
</p>

- **融入刘海。** 在 MacBook 上，复制后会有一个小标志从刘海中展开：应用在摄像头左侧，口袋在右侧。在其他屏幕上，它从屏幕上边缘出现。
- **Liquid Glass。** 在 macOS 26 及更高版本上，它就是系统自带的玻璃。在 Windows 上，只要在设置中开启，Copyard 会自己在面板边缘弯折光线。

## 从一开始就注重隐私

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/passwords-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/passwords-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/passwords-dark.webp">
    <img src="../../docs/images/passwords-light.webp" width="410" alt="复制的密码在列表中变成圆点。一天后它消失了，其他剪贴项仍在。">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/unseen-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/unseen-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/unseen-dark.webp">
    <img src="../../docs/images/unseen-light.webp" width="410" alt="视频通话中的两块屏幕。Copyard 的面板在你的屏幕上打开，其他人看不到。">
  </picture>
</p>

- Copyard 没有账号，也没有遥测。它只在这些情况下联网：检查新版本（如果你需要）、在你要求时获取词表和语言，以及在你连接其他设备后与它们通信。
- 密码管理器标为私密的内容不会被记录。看起来像密码的文本会在列表中隐藏；如果你开启相应设置，还会在最后一次使用的一天后清除。
- 共享屏幕时，一个开关就能让其他人看不到面板（Windows）。
- 你可以排除某些应用，也可以暂停记录。

[Copyard 保存什么，存放在哪里](../../docs/privacy.md)

<a id="download"></a>

## 下载

| 系统 | 文件 | |
| --- | --- | --- |
| **Windows** 10 和 11 | [**安装程序（.exe）**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe) | 适合大多数人，不需要管理员权限。 |
| | [安装包（.msi）](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64.msi) | 为电脑的所有用户安装，或安装到多台电脑上。 |
| | [便携版（.zip）](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-portable.zip) | 可从任何文件夹运行，也可以把剪贴项存放在那里。 |
| **macOS** 13 或更高版本 | [**磁盘映像（.dmg）**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg) | 适用于 Apple 芯片和 Intel。 |
| **Linux**（x86-64） | [**AppImage**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.AppImage) | 一个文件，适用于大多数发行版。 |
| | [.deb](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.deb) | Debian、Ubuntu、Mint 等。 |
| | [.rpm](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.rpm) | Fedora、openSUSE 等。 |
| | [.tar.gz](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.tar.gz) | 只有文件本身。 |
| **Android** 10 或更高版本 | [**应用（.apk）**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk) | 适用于 64 位 ARM 处理器的手机和平板电脑，几乎所有设备都是。 |

每个[发布版本](https://github.com/umutkocak/copyard/releases)都列出了更改内容，并附有文件的校验和。在 Windows 上，安装程序会询问是否允许 Copyard 自动保持最新，以及是否随 Windows 启动。这两项在设置中也有开关。

Copyard 支持 English、Deutsch、Español、Français、Português (Brasil)、Türkçe 和简体中文，一开始会使用你的系统语言。添加[另一种语言](../../CONTRIBUTING.md#translate-copyard)只需一个文件。

<details>
<summary><b>你的系统会发出警告。这里说明原因和解决办法。</b></summary>

<br>

Copyard 尚未签名，因为证书需要花钱，而新项目没有这笔钱。所以系统会提示不知道它是谁开发的。

- **Windows**：出现“Windows 已保护你的电脑”时，选择**更多信息**，然后选择**仍要运行**。
- **macOS**：打开一次 Copyard，在警告中点击**完成**。然后打开**系统设置**中的**隐私与安全性**，向下滚动，选择**仍要打开**。
- **Linux**：在属性中或用 `chmod +x` 将 AppImage 标记为可执行。
- **Android：** 手机询问时，允许浏览器或文件管理器安装应用。如果 Play Protect 不认识 Copyard，请选择**仍要安装**。

要确认某个文件来自此仓库，并且中途没有被改动，请使用 [GitHub CLI](https://cli.github.com) 运行 `gh attestation verify <file> --repo umutkocak/copyard`。

</details>

首次启动时，列表中会有几个剪贴项，展示各项功能的用法。如果快捷键已被其他应用占用，Copyard 会告诉你，并在它空出来之前改用相近的快捷键。并非所有功能在每个系统上都可用：[这张表格](../../docs/architecture.md#what-differs-between-systems)列出了差异。

## 与其他剪贴板管理器的比较

| | Copyard 0.3 | [Ditto](https://github.com/sabrogden/Ditto) 3.25 | [CopyQ](https://github.com/hluk/CopyQ) 17.0 | [Maccy](https://github.com/p0deje/Maccy) 2.8 | [EcoPaste](https://github.com/ayangweb/EcoPaste) 2.4 | [KwikPaste](https://github.com/ManSanDADADA/KwikPaste) 2.1 |
| --- | --- | --- | --- | --- | --- | --- |
| 系统 | Windows、macOS、Linux、Android | Windows | Windows、macOS、Linux | macOS | Windows、macOS、Linux | Windows、macOS |
| 学习剪贴项应该放入哪个文件夹 | **是** | 否 | 否 | 否 | 否 | 否 |
| 文件夹中的文件夹 | **是** | **是** | **是** | 否 | 否 | 否 |
| 离线按意思搜索 | **是**，可选 | 否 | 否 | 否 | 否 | 否 |
| 搜索容忍输入错误 | **是** | 否 | 否 | **是**，可选 | 否 | 否 |
| 搜索能找到图片中的文字 | Windows、macOS | 否 | 否 | **是** | 否 | 需要扩展 |
| 收集多次复制的内容，按顺序粘贴 | **是** | 否 | 需要脚本 | 否 | 否 | 否 |
| 只粘贴剪贴项的一部分，例如电话号码 | **是** | 从预览中复制 | 从预览中复制 | 否 | 从预览中复制 | **是** |
| 修改文本，例如转为大写 | **是** | **是** | 需要脚本 | 否 | 否 | 部分 |
| 隐藏识别出的密码和密钥 | **是** | 仅限自定义规则 | 需要脚本 | 仅限自定义规则 | **是** | **是** |
| 跳过密码管理器标记的内容 | **是** | 仅限旧标记 | **是** | **是** | 否 | **是** |
| 截图，带箭头、文字和模糊 | Windows、Linux（X11） | 否 | 否 | 否 | 否 | 需要扩展 |
| 面向 AI 助手的 MCP 服务器 | **是** | 否 | 否 | 否 | 否 | 否 |
| 在终端中搜索和添加剪贴项 | **是** | 只能粘贴一个 | **是** | 否 | 否 | 否 |
| 自己的脚本或插件 | 否 | **是** | **是** | Apple 快捷指令 | 否 | 否 |
| 电脑之间同步 | **是**，直接 | 局域网 | 共享文件夹 | 否 | 否 | **是** |
| 应用支持的语言数量 | 7 | 29 | 35 | 33 | 2 | 2 |
| 安装程序有系统认可的签名 | 否 | **是** | 否 | **是** | 否 | 否 |

于 2026年12月26日根据这些版本的源代码和文档核对。“否”表示应用本身不提供该功能。如有错误或过时之处，请[提交 issue](https://github.com/umutkocak/copyard/issues/new/choose)。

Copyard 是新项目，而 Ditto、CopyQ 和 Maccy 多年来一直受人信赖。如果你需要自己的脚本，目前选择其他几款会更合适。

## 从其他应用迁移

- **Ditto、CopyQ、Maccy、EcoPaste 或 KwikPaste**：你的旧剪贴项可以一起带过来。在设置中打开**导入和导出**，或运行 `copyard import ditto`。
- **Windows 剪贴板历史记录**（<kbd>Win</kbd>+<kbd>V</kbd>）：同一页面可以导入 Windows 仍然记得的内容。
- **Flameshot、ShareX 或 Greenshot**：如果你用它们标注和分享屏幕的一部分，Copyard 可以取代它们。它不能录制视频，也不能截取整个滚动页面。
- **ClipClip**：它的历史记录是加密的，因此只有你保存过的剪贴项可以带过来。在**导入和导出**中选择存放它们的文件夹。

## 按键

| 按键 | 作用 |
| --- | --- |
| <kbd>Enter</kbd> | 粘贴 |
| <kbd>Shift</kbd>+<kbd>Enter</kbd> | 不带格式粘贴 |
| <kbd>Ctrl</kbd>+<kbd>Enter</kbd> | 依次粘贴每一行或每个单元格 |
| <kbd>1</kbd> 至 <kbd>9</kbd> | 粘贴对应编号的剪贴项。在宽面板中需同时按住 <kbd>Ctrl</kbd> |
| <kbd>空格</kbd> | 显示完整的剪贴项 |
| <kbd>Tab</kbd> | 把输入的词变成筛选条件，或转到下一个文件夹 |
| <kbd>Alt</kbd>+<kbd>Enter</kbd> | 显示同一时间前后复制的内容 |
| <kbd>Ctrl</kbd>+<kbd>P</kbd> | 固定 |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | 留在屏幕上 |
| <kbd>Ctrl</kbd>+<kbd>G</kbd> | 移到文件夹 |
| <kbd>Ctrl</kbd>+<kbd>E</kbd> | 编辑 |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | 对剪贴项的其他所有操作 |
| <kbd>Ctrl</kbd>+<kbd>B</kbd> | 在面板和菜单之间切换 |

在 Mac 上，表中的 <kbd>Ctrl</kbd> 换成 <kbd>⌘</kbd>。设置中列出了所有按键。

<a id="speed"></a>

## 速度

2026年12月26日使用发布版本在 Windows 11 上测量，配置为 Ryzen 9 7900X3D、Radeon RX 7800 XT 和 4K 显示器。计时从 Copyard 收到快捷键开始，到面板连同全部内容显示出来为止。

| | 时间 |
| --- | --- |
| 打开面板 | 12 毫秒（打开 19 次的中位数） |
| 有 100,000 个剪贴项时打开面板 | 11 至 14 毫秒（打开 5 次） |
| 同样情况，闲置一段时间后 | 19 至 20 毫秒（打开 2 次） |
| 启动 Copyard | 0.2 秒 |

关闭面板几秒后，Copyard 会释放内存，因此闲置后首次打开会稍慢一些。等待期间，它约占用 2 MB 物理内存，预留约 50 MB，每十秒最多使用 16 毫秒的处理器时间，与其他设备连接时约为 40 毫秒。设置的“关于”页面会显示你自己电脑上的数据。

## 常见问题

**Copyard 免费吗？** 免费。没有付费版本，代码以 Apache License 2.0 开源。

**AI 会把我的剪贴项发送到别处吗？** 不会。分组、文件夹推荐、按意思搜索和识别图片中的文字都在你的电脑上完成，无需联网。只有你自己连接的助手才会把剪贴项带出 Copyard。

**用的是哪种 AI？** 三个小东西。第一个认识能说明主题的词语、网站和应用，涵盖七种语言，用来形成分组。第二个从你归类的剪贴项中学习，就像垃圾邮件过滤器从你的邮件中学习一样。第三个是一份词表，知道英语和土耳其语中哪些词意思相近。

**能在电脑之间同步剪贴项吗？** 可以，也能与 Android 手机同步。在设置的“设备”中连接即可。不连接时，不会向任何地方发送内容。

**键盘会发送我输入的内容吗？** 不会。猜词、学习和翻译都在手机上完成。只有你在 GIF 中搜索的内容会发给 KLIPY，你说的话会交给手机的语音识别。

**有 iPhone 应用吗？** 暂时还没有。

**支持 Wayland 吗？** 大部分支持。Copyard 可以在那里显示历史记录，但 Wayland 不允许应用替你按键，因此选好剪贴项后，需要你自己按 <kbd>Ctrl</kbd>+<kbd>V</kbd> 粘贴。

## 参与其中

欢迎提交错误报告、想法和 pull request。[CONTRIBUTING.md](../../CONTRIBUTING.md) 介绍如何构建和测试 Copyard，[docs/architecture.md](../../docs/architecture.md) 介绍它的内部原理。Copyard 在 Windows 11 上开发。如果你使用 Mac 或 Linux，用上一天 Copyard 并报告哪里出了问题，比大多数代码更有帮助。

点一颗星，能帮助更多人发现 Copyard。

## 许可证

Copyard 由 [Umut Koçak](https://github.com/umutkocak) 和所有[参与者](https://github.com/umutkocak/copyard/graphs/contributors)共同制作。它是采用 [Apache License 2.0](../../LICENSE) 的自由软件。
