# Changelog

This file lists the changes that people who use Copyard will notice. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the version numbers follow
[Semantic Versioning](https://semver.org).

## [Unreleased]

## [0.3.1] - 2027-01-02

### Added

- On Android, the keyboard is there from the start of the phone, before it is unlocked for the first time. So it can be
  the only one, also with a password that has letters.

### Security

- On an Android phone that is locked with a password of letters, the keyboard on the lock screen led to the clips, and
  to everything else in its menu. Whoever held the phone could read them. While the phone is locked, there are only the
  keys now. Please update if you use the keyboard of 0.3.0.

## [0.3.0] - 2027-01-02

### Added

- The same clips on all your devices. Connect computers and phones in the settings under “Devices”, by scanning a code
  or comparing a number. What you copy on one is on the others a moment later, with its folder, pin, title and note.
  The devices talk to each other directly and encrypted, without an account. Passwords, keys and copied files stay
  where they are.
- Copyard for Android. Your clips as cards that show at a glance what they are, a keyboard that puts them into any
  app, and “Save to Copyard” in the menu of every selected text and in every share sheet. Whoever prefers a list to the
  cards switches with the button at the top.
  - Paste several clips one after the other, or the lines of one, for example into a form.
  - Copy only the code, the address or the phone number out of a text, or the whole of it in another form.
  - The keyboard types as well: accents and numbers on a held letter, emojis, words and clips that fit, a swipe over
    the space bar for the cursor. Whoever only came for a clip gets the usual keyboard back.
    It looks and works like the keyboard most phones have: a number row, a height and a place of your choice, one
    hand, floating, and a panel to move the cursor and select. Shift changes the letters of a selected text. Which
    tools are in the bar over the letters and which in the menu is up to you.
  - What you have just copied stands in the middle of that bar, one tap away from the field. For a moment you can take
    the copy back, and also what you pasted, cut or deleted as a whole.
  - It guesses the word you type and the next one, in two languages at once if you want, learns the words you use, and can
    correct slips. You can also glide over the letters without lifting your finger. All of that stays on the phone.
  - What a password manager has for a field, or the code out of a message, stands over the letters.
  - Emojis by their names, one that fits the word you have just typed, emoticons, and GIFs and stickers from KLIPY,
    with a free key of your own. In messengers that know stickers, such as WhatsApp, a GIF can also go as a sticker that
    moves.
  - Themes: the colors of your wallpaper, as long as you choose nothing else, light, dark and black, thirteen colors, nine gradients, or a picture of your own.
  - It translates while you type, into 19 languages and without the internet, and it writes down what you say. Clips can
    be translated, too, in the keyboard and in the app.
  - Screenshots become clips by themselves, if you turn that on.
  - “Paste from Copyard” in the menu of a selected text, a tile that opens the clips over any app, and a widget.
  - A lock that asks for your finger, your face or the code of the phone.
- Clips from another device say so, on the card and in the details.

### Changed

- On Windows and Linux, Copyard is set in Inter, so that it looks the same on all your devices.

## [0.2.1] - 2026-12-29

### Changed

- In the small menu, the numbers of the clips go on after 9 while you scroll. They began with 1 again on every
  part of the list. The digits 1 to 9 always paste the first nine clips of the list, and only while you see them.
- Text that looks like a password or a key stays in the history like everything else, still hidden. Copyard
  erased it a day after its last use. You can turn that on in the settings under “Recording”. An update does
  not change what is set on your computer.

### Fixed

- The portable version for Windows showed an empty history after the computer started, if “Start with Windows”
  was on. Windows started it without its folder. The clips were never deleted: open `copyard-portable.cmd` of
  the new version once, and they are there after every start.
- The close button of the settings needed two or three clicks at times on Windows, and so did the two buttons
  next to it. Their upper edge works now as well.

## [0.2.0] - 2026-12-27

Copyard speaks seven languages, makes its groups by itself and keeps itself up to date.

### Added

- Groups that make themselves. From the first copy on, Copyard sees what a clip is about and lists the groups
  in the panel: AI prompts, code, shopping, money, travel, recipes, work and more. You do nothing for it, and it
  happens on your computer. A right click makes a folder of a group.
- The app and the Windows installer speak English, German, Spanish, French, Brazilian Portuguese, Turkish and
  Simplified Chinese. Copyard begins with the language of your system, and you can choose another one in the
  settings.
- Automatic updates on Windows. The installer asks for them, and there is a switch in the settings. Copyard
  updates itself while you do not use it.
- Liquid Glass. On macOS 26 and later it is the glass of the system. On Windows, Copyard bends the light at the
  edges of the panel itself; turn it on in the settings under “Appearance”.
- Your clips can come along from CopyQ and Maccy.
- `Copyard.mcpb`, a file that apps for AI assistants install with one click. It leads them to the Copyard on your
  computer, which still asks you what they may see.

### Changed

- The island looks like the notch of a MacBook and grows out of the top edge of the screen. On a MacBook it sits
  in the notch, with the app at the left of the camera and the pocket at the right. The floating one of before is
  a choice in the settings.
- Copyard keeps a third less memory while it waits: about 50 MB instead of 76 MB on the computer it was measured
  on, of which about 2 MB are in RAM.
- “Start with Windows” and the switches for new versions are together on the first page of the settings.

## [0.1.0] - 2026-12-27

The first version.

### Added

- A history of what you copy: text with its formatting, images and files. It stays on your computer.
- A panel that opens over any app with Ctrl+Shift+V, or Cmd+Shift+V on a Mac. Choose a clip, and
  Copyard pastes it into the app you came from.
- Two views of the panel: folders, clips and details side by side, or a small menu with one line for
  each clip.
- The panel can stay open next to your work. A clip goes into the window you used last, and the
  shortcut brings the panel back to the front.
- Links, email addresses, phone numbers, colors and code are recognized as what they are.
- Search ignores accents and capital letters. It understands filters such as `type:image`,
  `app:chrome`, `in:work`, `is:pinned` and `since:7d`.
- Search understands words such as “links from yesterday”, in English and in Turkish, and shows close
  words when nothing has the word you typed. The list follows while you are still typing the sentence.
  A terminal understands it too.
- On Windows and macOS, search also finds an image by the text in it.
- Search by meaning, with a list of words that you can download in the settings: “car” also finds clips
  about a vehicle, and “vacation” those about a holiday.
- The page a copy came from. A clip names the site, search finds what you copied there, and one click
  opens the page again. Sign-in data in the address is left out.
- Pins and folders. Rules put new clips into a folder, and Copyard suggests folders by comparing a
  new clip with the ones you filed before.
- Undo after you delete, move or pin clips, and after you delete a folder.
- Copyard tells you when files you copied were moved or deleted, or when their drive cannot be
  reached.
- A damaged history is never thrown away. Copyard keeps it, begins a new one and shows you where the
  old one is.
- Text actions, for example to change the case, sort lines, format JSON or remove tracking codes from
  links.
- A stack: collect several copies, then paste them one after the other.
- Type a clip key by key with Ctrl+Shift+Enter, for password fields and remote desktops that refuse a
  paste. The clipboard stays as it is. (Windows only)
- Fill in a form from one copy. Choose a clip with several lines, table cells or values, press
  Ctrl+Enter, and every Ctrl+V pastes the next one. Copyard can press Tab or Enter after each. On a
  Mac the keys are Cmd+Enter and Cmd+V.
- Drag clips out of the panel into any app. In a folder a clip becomes a file, and an app that takes no
  drops gets it pasted. (Windows)
- What password managers mark as private is not recorded. Text that looks like a password is hidden
  in lists, and you can choose apps that Copyard ignores.
- Screenshots of a part of the screen, with arrows, text, numbers and blurred places, and a way to
  copy the words on the screen. (Not on macOS yet)
- Keep a clip or a screenshot on the screen, above everything else. Drag it where you need it, turn
  the wheel for its size, and hold Shift to let more of what is behind it shine through.
- Show your screen in a video call without showing your clips. One switch leaves the panel out of shared
  screens, recordings and screenshots. (Windows only)
- Import from Ditto, EcoPaste, KwikPaste, the history of Windows and folders with files. Export of
  everything into one ZIP file.
- Commands for the terminal, such as `copyard search invoice` or `copyard list --json`.
- AI assistants such as Claude, Codex and Cursor can search your clips if you allow it. You choose
  the folders they see, and the settings list what they did.
- How fast Copyard is on your computer: the settings show how long the panel takes to open, and how
  much memory it uses.
- A guide shows what Copyard can do, one short drawing at a time, with a button to try each thing. It is
  in the settings, in the menu of the panel, and behind `copyard guide`.
- “Check for updates” in the settings, and a check once a day if you turn it on. On Windows, a copy that
  was installed updates itself with one click.
- Packages for Windows, macOS and Linux.

[Unreleased]: https://github.com/umutkocak/copyard/compare/v0.3.1...main
[0.3.1]: https://github.com/umutkocak/copyard/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/umutkocak/copyard/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/umutkocak/copyard/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/umutkocak/copyard/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/umutkocak/copyard/releases/tag/v0.1.0
