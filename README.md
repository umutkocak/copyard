<div align="center">

<img src="crates/copyard/assets/app/copyard-256.png" width="112" alt="The logo of Copyard, a denim pocket with clips in it">

# Copyard

**Clipboard manager for your computer and your phone, with local AI, an MCP server and screenshots.**<br>
Free and open source, for Windows, macOS, Linux and Android.

<!-- badges -->
[![Version](https://img.shields.io/github/v/release/umutkocak/copyard?style=for-the-badge&logo=github&label=version&color=2B5FD4)](https://github.com/umutkocak/copyard/releases/latest)
[![License](https://img.shields.io/github/license/umutkocak/copyard?style=for-the-badge&logo=opensourceinitiative&logoColor=white&color=5B9A1F)](LICENSE)
[![Tests](https://img.shields.io/github/actions/workflow/status/umutkocak/copyard/ci.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=tests)](https://github.com/umutkocak/copyard/actions/workflows/ci.yml)
[![Website](https://img.shields.io/badge/website-copyard-1E3F9A?style=for-the-badge&logo=googlechrome&logoColor=white)](https://umutkocak.github.io/copyard/)
[![Pull requests are welcome](https://img.shields.io/badge/PRs-welcome-F8694A?style=for-the-badge&logo=github)](CONTRIBUTING.md)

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

[<img src="docs/images/get-windows.svg" height="48" alt="Download for Windows">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe)
[<img src="docs/images/get-macos.svg" height="48" alt="Download for macOS">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg)
[<img src="docs/images/get-linux.svg" height="48" alt="Download for Linux">](#download)
[<img src="docs/images/get-android.svg" height="48" alt="Download for Android">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk)

🌐 [Website](https://umutkocak.github.io/copyard/) · 📦 [All downloads](#download) · ✨ [What is new](CHANGELOG.md) · 🔒 [Privacy](docs/privacy.md)

<!-- languages -->
**English** · [Deutsch](docs/readme/README.de.md) · [Español](docs/readme/README.es.md) · [Français](docs/readme/README.fr.md) · [Português](docs/readme/README.pt-BR.md) · [Türkçe](docs/readme/README.tr.md) · [简体中文](docs/readme/README.zh-CN.md)
<!-- /languages -->

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/tour-dark-still.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/tour-light-still.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/tour-dark.webp">
  <img src="docs/images/tour-light.webp" width="900" alt="The panel of Copyard. One click moves a copied recipe into the folder Copyard suggests. Then someone types “links from yesterday”, and the list shows two links.">
</picture>

</div>

Copyard is a free, open-source clipboard manager and screenshot tool for Windows, macOS, Linux and Android. It
keeps everything you copy and finds it again when you describe it. A small AI on your own computer
suggests folders for new clips, and Claude, Codex and Cursor can search your clips over MCP if you let
them. There is no account and no cloud. What you copy on one of your devices is on the others a moment later.

Copy things as you always do. Press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>V</kbd>, or
<kbd>⌘</kbd>+<kbd>⇧</kbd>+<kbd>V</kbd> on a Mac, choose a clip, and Copyard pastes it into the app you
came from. The panel is there about 12 milliseconds after the shortcut, also with 100,000 clips
([how that was measured](#speed)). Copyard is written in Rust and draws its windows on the graphics card,
without a web view.

## The same clips on all your devices

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/devices-dark.webp">
    <img src="docs/images/devices-light.webp" width="900" alt="The clips of a computer and a phone side by side. They are the same: a link, some code, a green color, a picture of a sunset and a message.">
  </picture>
</p>

- **Copy on one, paste on the other.** Connect your computers and your Android phone once, with a code to scan or a
  number to compare. What you copy on one is on the others a moment later, with its folder, pin and name.
- **Directly and encrypted.** The devices talk to each other without an account, and nobody in between can read a
  clip. They find each other in your network. If you turn on “Everywhere”, servers of the
  [iroh](https://www.iroh.computer) project help them to meet when you are away; they see no clips either.
- Passwords, keys and copied files stay where they are. What you delete is deleted everywhere.

## An app and a keyboard for Android

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/cards-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/cards-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/cards-dark.webp">
    <img src="docs/images/cards-light.webp" width="410" alt="The clips on the phone, first as cards, then as a list with one clip in each row.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/swipe-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/swipe-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/swipe-dark.webp">
    <img src="docs/images/swipe-light.webp" width="410" alt="Someone writes “Sounds great see you at eight” by gliding over the letters of the keyboard.">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/translate-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/translate-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/translate-dark.webp">
    <img src="docs/images/translate-light.webp" width="410" alt="Someone writes “We are at the station” in English, and the chat gets it in Spanish.">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/looks-dark.webp">
    <img src="docs/images/looks-light.webp" width="410" alt="The keyboard in four looks, each with other colors.">
  </picture>
</p>

- **Your clips at a glance,** as cards or as a list. Save from everywhere with Share, or by selecting text.
  Screenshots become clips by themselves, if you turn that on.
- **A keyboard with your clips in it.** One tap puts a clip into any app, and several go into a form one by one. What
  you have just copied waits above the keys.
- **It writes as well.** Glide over the letters, let it finish your words, or speak. It knows six languages, two of
  them at once, and learns the words you use.
- **It translates while you type,** into 19 languages and without the internet.
- **It looks the way you like:** in the colors of your wallpaper, in a color or a gradient, or with a picture of your
  own. Height, number row and place are up to you.
- **GIFs and stickers** come from [KLIPY](https://klipy.com), with a free key of your own.
- **What you type stays on the phone.** There is a widget, too, and a lock with your finger or your face.
- Android shows the clipboard only to the app in front and to the chosen keyboard. So other copies arrive when you
  open Copyard or its keyboard.

## Find a clip by describing it

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/ask-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/ask-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/ask-dark.webp">
    <img src="docs/images/ask-light.webp" width="410" alt="“links from yesterday” leaves two links in the list, and “pictures from Chrome” the only image from Chrome.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/meaning-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/meaning-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/meaning-dark.webp">
    <img src="docs/images/meaning-light.webp" width="410" alt="No clip has the word “vacation”, but the search finds one that says “Holiday in Lisbon”.">
  </picture>
</p>

- **Say what you remember:** “links from yesterday”, “screenshots from Chrome last week”, “code from 3 days
  ago”. Copyard understands English and Turkish, and the list follows while you type.
- **Search by meaning:** “vacation” finds the note about a holiday, and “car” finds one about a vehicle. This
  works offline with a list of words that you can get in the settings (10 MB).
- **Search in pictures:** the text in an image is found too, on Windows and macOS.
- Accents, capital letters and typing mistakes do not get in the way.
- <kbd>Alt</kbd>+<kbd>Enter</kbd> shows what else you copied around the same time.
- `type:image in:work since:7d` says it exactly.

## Folders that learn, with AI on your computer

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/folders-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/folders-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/folders-dark.webp">
    <img src="docs/images/folders-light.webp" width="410" alt="Two clips go into the folder Lisbon. The next clip that fits comes with a suggestion for this folder, and one click accepts it.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/island-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/island-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/island-dark.webp">
    <img src="docs/images/island-light.webp" width="410" alt="After a copy, a small sign at the top of the screen offers the folder Lisbon, and one click puts the clip there. Later the sign shows which clip is pasted next.">
  </picture>
</p>

- **Groups make themselves.** From the first copy on, Copyard sees what a clip is about and lists the groups in
  the panel: code, AI prompts, shopping, money, travel, recipes and more. You do nothing for it. A clip that
  fits none of them well stays where it is.
- **It learns from you.** Put a few clips into a folder, and Copyard offers that folder for the next one that
  fits: in the list, or in a small sign at the top of the screen. One click accepts it.
- **It stays with you.** All of this goes by the words of a clip, its app and its web site. It is no chatbot and
  no large language model, and nothing leaves your computer for it.
- **Rules** sort without asking: everything from an app, from a site or with a certain word.
- Folders can hold folders. Pins, names and notes keep important clips at hand, and you can take back what
  you deleted, moved or pinned.

## Paste it your way

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/form-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/form-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/form-dark.webp">
    <img src="docs/images/form-light.webp" width="410" alt="One clip with a name, an email address and a phone number fills in a form. Every Ctrl+V pastes the next line into the next field.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/stack-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/stack-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/stack-dark.webp">
    <img src="docs/images/stack-light.webp" width="410" alt="Three lines are copied one after another. Then Ctrl+V pastes them into a note in the same order.">
  </picture>
</p>

- **Fill in a form from one copy.** Press <kbd>Ctrl</kbd>+<kbd>Enter</kbd> on a clip with several lines or cells,
  and every <kbd>Ctrl</kbd>+<kbd>V</kbd> pastes the next one.
- **Collect, then paste.** Copy several things without going back and forth, and paste them in the same order.
- **Change it on the way:** without formatting, in capital letters, with sorted lines, as tidy JSON, or a link
  without its tracking codes.
- Drag clips into other apps, or let Copyard type them where a paste is refused (Windows).

Do you like it smaller? Beside the wide panel there is a menu that opens at the pointer. A number pastes a
clip, and the folders open next to it. <kbd>Ctrl</kbd>+<kbd>B</kbd> changes between the two.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/menu-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/menu-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/menu-dark.webp">
    <img src="docs/images/menu-light.webp" width="640" alt="The small menu of Copyard: nine clips with numbers, below them the folders. A copied picture is shown large, then the folder Work opens beside the menu.">
  </picture>
</p>

## Screenshots, and the words in them

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/screenshot-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/screenshot-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/screenshot-dark.webp">
    <img src="docs/images/screenshot-light.webp" width="830" alt="Someone chooses a part of the screen, blurs a card number, draws an arrow to a booking code and writes “Needed at the gate” next to it.">
  </picture>
</p>

- **Choose a window or a part of the screen**, draw arrows, frames, text and numbers on it, and blur what nobody
  should see. Then copy it or save it. This works on Windows and on Linux with X11.
- **Copy words you cannot select** (OCR): draw a frame around them, in a video, a photo or a scanned page
  (Windows).
- **Keep it in sight:** a screenshot or a clip can stay on the screen, above all windows, while you work with it.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/words-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/words-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/words-dark.webp">
    <img src="docs/images/words-light.webp" width="410" alt="Someone draws a frame around a street sign in a video, and Copyard reads the words on it.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/keep-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/keep-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/keep-dark.webp">
    <img src="docs/images/keep-light.webp" width="410" alt="A copied booking code stays above the other windows as a small card while someone types it into a form.">
  </picture>
</p>

## An MCP server for Claude, Codex and Cursor

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/assistants-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/assistants-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/assistants-dark.webp">
    <img src="docs/images/assistants-light.webp" width="410" alt="An assistant is asked “When do we land, and where do I sit?”. It looks into the folder Lisbon, the only one it may read, and answers.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/terminal-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/terminal-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/terminal-dark.webp">
    <img src="docs/images/terminal-light.webp" width="410" alt="In a terminal, “copyard search lisbon” lists three clips, and “copyard copy 18” puts one of them back on the clipboard.">
  </picture>
</p>

Copyard speaks the [Model Context Protocol](https://modelcontextprotocol.io), so an assistant can look something
up in your clips or save a new one. Ask Claude for “the address I copied on Monday”.

- It is off until you allow it, and you choose which folders the assistants see.
- They never get passwords, keys or clips from apps you excluded.
- The settings list what each assistant searched and read. Keep in mind that an assistant usually sends what it
  reads to the company that runs it.

The settings have the lines that connect Claude Code, Claude Desktop, Codex and Cursor. In a terminal,
`copyard mcp --setup claude-code` prints them.

## A clipboard history for the terminal

```sh
copyard search links from yesterday
copyard search in:work type:link --json
git diff | copyard add
copyard copy 42
```

Every command prints plain text for you or JSON for a script. `copyard help` explains them all, and
`copyard guide` shows what the app can do.

## Made for your screen

<p align="center">
  <img src="docs/images/glass.webp" width="830" alt="The panel of Copyard over two windows. At the edges of its glass, the text behind it is bent and turned over.">
</p>

- **In the notch.** On a MacBook, a small sign grows out of the notch after a copy: the app at the left of the camera, a
  pocket at the right. On every other screen it comes out of the top edge.
- **Liquid Glass.** On macOS 26 and later it is the glass of the system. On Windows, Copyard bends the light at the edges
  of its panel itself, once you turn that on in the settings.

## Private from the start

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/passwords-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/passwords-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/passwords-dark.webp">
    <img src="docs/images/passwords-light.webp" width="410" alt="A copied password turns into dots in the list. A day later it is gone, and the other clips are still there.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/images/unseen-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/unseen-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/unseen-dark.webp">
    <img src="docs/images/unseen-light.webp" width="410" alt="Two screens during a video call. The panel of Copyard opens on yours, and the others do not see it.">
  </picture>
</p>

- Copyard has no account and no telemetry. It goes online for new versions, if you want them, for lists of words and
  languages when you ask for them, and to reach your other devices once you have connected them.
- What a password manager marks as private is not recorded. Text that looks like a password is hidden in the
  list, and erased a day after you last used it if you turn that on.
- One switch hides the panel from the others when you share your screen (Windows).
- You can leave out apps and pause the recording.

[What Copyard stores, and where](docs/privacy.md)

## Download

| System | File | |
| --- | --- | --- |
| **Windows** 10 and 11 | [**Installer (.exe)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe) | For most people. It needs no administrator rights. |
| | [Package (.msi)](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64.msi) | To install it for all users of a computer, or on many computers. |
| | [Portable (.zip)](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-portable.zip) | Runs from any folder and can keep its clips there. |
| **macOS** 13 or later | [**Disk image (.dmg)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg) | For Apple silicon and Intel. |
| **Linux** (x86-64) | [**AppImage**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.AppImage) | One file for most distributions. |
| | [.deb](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.deb) | Debian, Ubuntu, Mint and others. |
| | [.rpm](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.rpm) | Fedora, openSUSE and others. |
| | [.tar.gz](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.tar.gz) | The bare files. |
| **Android** 10 or later | [**App (.apk)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk) | For phones and tablets with a 64-bit ARM processor, which nearly all have. |

Every [release](https://github.com/umutkocak/copyard/releases) lists its changes and has the checksums of
its files. On Windows, the installer asks whether Copyard may keep itself up to date and start with Windows. Both
are switches in the settings, too.

Copyard speaks English, Deutsch, Español, Français, Português (Brasil), Türkçe and 简体中文, and begins with the
language of your system. [Another language](CONTRIBUTING.md#translate-copyard) is one file.

<details>
<summary><b>Your system will warn you. Here is why, and what to do.</b></summary>

<br>

Copyard is not signed yet, because the certificates cost money that a new project does not have. So the systems
say that they do not know who made it.

- **Windows:** when “Windows protected your PC” appears, choose **More info** and then **Run anyway**.
- **macOS:** open Copyard once and click **Done** in the warning. Then open **System Settings**, **Privacy &
  Security**, scroll down and choose **Open Anyway**.
- **Linux:** mark the AppImage as executable, in its properties or with `chmod +x`.
- **Android:** allow your browser or file manager to install apps when the phone asks. If Play Protect does not know Copyard,
  choose **Install anyway**.

To be sure that a file comes from this repository and was not changed on its way, run
`gh attestation verify <file> --repo umutkocak/copyard` with the [GitHub CLI](https://cli.github.com).

</details>

The first start puts a few clips into the list that show how everything works. If another app already uses the
shortcut, Copyard says so and takes a similar one until it is free. Not everything works on every system:
[this table](docs/architecture.md#what-differs-between-systems) shows the differences.

## Compared with other clipboard managers

| | Copyard 0.3 | [Ditto](https://github.com/sabrogden/Ditto) 3.25 | [CopyQ](https://github.com/hluk/CopyQ) 17.0 | [Maccy](https://github.com/p0deje/Maccy) 2.8 | [EcoPaste](https://github.com/ayangweb/EcoPaste) 2.4 | [KwikPaste](https://github.com/ManSanDADADA/KwikPaste) 2.1 |
| --- | --- | --- | --- | --- | --- | --- |
| Systems | Windows, macOS, Linux, Android | Windows | Windows, macOS, Linux | macOS | Windows, macOS, Linux | Windows, macOS |
| Learns which folder a clip belongs in | **Yes** | No | No | No | No | No |
| Folders inside folders | **Yes** | **Yes** | **Yes** | No | No | No |
| Search by meaning, offline | **Yes**, as an option | No | No | No | No | No |
| Search forgives typing mistakes | **Yes** | No | No | **Yes**, as an option | No | No |
| Search finds the words in pictures | Windows, macOS | No | No | **Yes** | No | With an extension |
| Collect copies, paste them in order | **Yes** | No | With a script | No | No | No |
| Paste one part of a clip, such as a phone number | **Yes** | Copy from preview | Copy from preview | No | Copy from preview | **Yes** |
| Change the text, such as to capitals | **Yes** | **Yes** | With a script | No | No | Partly |
| Hides passwords and keys it recognises | **Yes** | Own patterns only | With a script | Own patterns only | **Yes** | **Yes** |
| Skips what password managers mark | **Yes** | Older mark only | **Yes** | **Yes** | No | **Yes** |
| Screenshots with arrows, text and blur | Windows, Linux (X11) | No | No | No | No | With an extension |
| MCP server for AI assistants | **Yes** | No | No | No | No | No |
| Search and add clips in a terminal | **Yes** | Only paste one | **Yes** | No | No | No |
| Scripts or plug-ins of your own | No | **Yes** | **Yes** | Apple Shortcuts | No | No |
| Sync between computers | **Yes**, direct | Local network | Shared folder | No | No | **Yes** |
| Languages of the app | 7 | 29 | 35 | 33 | 2 | 2 |
| Installers signed for the system | No | **Yes** | No | **Yes** | No | No |

Checked on 26 December 2026 in the source code and the documents of these versions. “No” means that the app
itself does not bring it. If something is wrong or out of date, please
[open an issue](https://github.com/umutkocak/copyard/issues/new/choose).

Copyard is new, while people have relied on Ditto, CopyQ and Maccy for years. If you need scripts of your own, one of
the others is the better choice today.

## Coming from another app

- **Ditto, CopyQ, Maccy, EcoPaste or KwikPaste:** your old clips can come along. Open **Import and export** in the
  settings, or run `copyard import ditto`.
- **The clipboard history of Windows** (<kbd>Win</kbd>+<kbd>V</kbd>): the same page brings in what Windows still
  remembers.
- **Flameshot, ShareX or Greenshot:** Copyard can take their place when you mark and share parts of the screen.
  It does not record videos and does not take pictures of whole scrolling pages.
- **ClipClip:** its history is encrypted, so only the clips you saved can come along. Choose the folder with them
  under **Import and export**.

## Keys

| Keys | What they do |
| --- | --- |
| <kbd>Enter</kbd> | Paste |
| <kbd>Shift</kbd>+<kbd>Enter</kbd> | Paste without formatting |
| <kbd>Ctrl</kbd>+<kbd>Enter</kbd> | Paste its lines or cells one by one |
| <kbd>1</kbd> to <kbd>9</kbd> | Paste the clip with this number. In the wide panel with <kbd>Ctrl</kbd> |
| <kbd>Space</kbd> | Show the whole clip |
| <kbd>Tab</kbd> | Turn the words you typed into a filter, or go to the next folder |
| <kbd>Alt</kbd>+<kbd>Enter</kbd> | Show what you copied around the same time |
| <kbd>Ctrl</kbd>+<kbd>P</kbd> | Pin |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | Keep it on the screen |
| <kbd>Ctrl</kbd>+<kbd>G</kbd> | Move to a folder |
| <kbd>Ctrl</kbd>+<kbd>E</kbd> | Edit |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Everything else you can do with a clip |
| <kbd>Ctrl</kbd>+<kbd>B</kbd> | Change between the panel and the menu |

On a Mac it is <kbd>⌘</kbd> where this table says <kbd>Ctrl</kbd>. The settings list all keys.

## Speed

Measured on 26 December 2026 with a release build on Windows 11, with a Ryzen 9 7900X3D, a Radeon RX 7800 XT and
a 4K monitor. The time runs from the moment Copyard hears of the shortcut until the panel is shown with
everything in it.

| | Time |
| --- | --- |
| The panel opens | 12 ms (median of 19 openings) |
| The panel opens with 100,000 clips | 11 to 14 ms (5 openings) |
| The same after a rest | 19 to 20 ms (2 openings) |
| Copyard starts | 0.2 s |

A few seconds after you close the panel, Copyard gives memory back, so the first opening after a rest takes a
little longer. While it waits, about 2 MB of it are in RAM, it has reserved about 50 MB, and it uses at most 16 ms of processor time in ten
seconds, or about 40 ms when it is connected with other devices. The settings show the numbers of your own computer under “About”.

## Questions

**Is Copyard free?** Yes. There is no paid version, and the code is open under the Apache License 2.0.

**Does the AI send my clips somewhere?** No. The groups, the folder suggestions, the search by meaning and the reading of
pictures all happen on your computer, and they work without the internet. Only an assistant that you connect
yourself takes clips out of Copyard.

**Which AI is it?** Three small things. One knows words, sites and apps that speak for a topic, in seven languages,
and makes the groups. One learns from the clips you file, as a spam filter learns from your mail. The third is a
list that knows which words are close to each other, in English and Turkish.

**Can it sync my clips between computers?** Yes, and with an Android phone. Connect them in the settings under
“Devices”. Without that, nothing is sent anywhere.

**Does the keyboard send what I type?** No. It guesses, learns and translates on the phone. Only what you search among the
GIFs goes to KLIPY, and what you say goes to the speech recognition of your phone.

**Is there an app for the iPhone?** Not yet.

**Does it work with Wayland?** Mostly. Copyard shows its history there, but Wayland does not let apps press keys for
you, so you paste a chosen clip with <kbd>Ctrl</kbd>+<kbd>V</kbd>.

## Take part

Bugs, ideas and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) says how to build and test Copyard,
and [docs/architecture.md](docs/architecture.md) how it works inside. Copyard is developed on Windows 11. If you
use a Mac or Linux, a day with Copyard and a report of what breaks helps more than most code.

A star helps others to find Copyard.

## License

Copyard is made by [Umut Koçak](https://github.com/umutkocak) and everyone who
[takes part](https://github.com/umutkocak/copyard/graphs/contributors). It is free software under the
[Apache License 2.0](LICENSE).
