# Privacy

Copyard keeps what you copy on your computer. It has no account, no telemetry and no crash reports.

## What is stored

For every clip:

- the content, in the formats the app offered: plain text, formatted text (HTML and RTF), images,
  and for copied files their paths, not the files themselves;
- the app it came from, with its name and icon;
- the address of the web page it came from, if the browser gave one. Copyard first takes out what it
  recognizes as sign-in data, such as tokens and the links for a new password, and what is only there
  to follow you. You can turn addresses off;
- when you copied it, when you last used it and how often;
- the title, note, folder and pin you gave it;
- for images, a small preview and, on Windows and macOS, the text in them, so that search finds it.
  The operating system reads that text on your computer. You can turn this off.

Copyard also stores your settings, your folders and rules, and a log of warnings and errors. The log
does not contain clips.

## What is not stored

- Copies that their app marks as private, as most password managers do. The marks are listed
  [below](#private-marks).
- Copies from the best-known password managers inside a browser: their extensions and their web
  pages. Those do not mark their copies, so Copyard goes by the address of the page. Firefox does not
  give it for plain text on Windows.
- Copies from apps that you put on the ignore list. This does not work on Linux with Wayland, because
  Copyard cannot see there which app a copy comes from.
- Anything you copy while Copyard is paused.
- Types you turned off, and text or images above the size limit.
- Text that looks like a password, a key or a card number, if you turn that on. Otherwise Copyard
  keeps such text and hides it in lists. It can also erase it some time after you last used it, such
  as an hour or a day; that is off until you turn it on in the settings under “Recording”. Versions
  before 0.2.1 began with one day, and an update keeps what is set. Copyard recognizes common forms
  only, so do not rely on it.

With “Liquid Glass” turned on, Copyard on Windows takes one picture of what is behind its panel each time the
panel opens. It needs that to bend the light at the edges of the glass. The picture stays in memory, is never
saved or sent, and is forgotten when the panel closes, or after 20 seconds. This is off until you turn it on.

## Where it is stored

| System | Folder |
| --- | --- |
| Windows | `%LOCALAPPDATA%\Copyard` |
| macOS | `~/Library/Application Support/Copyard` |
| Linux | `~/.local/share/copyard`, or `$XDG_DATA_HOME/copyard` if that is set |

If the variable `COPYARD_DATA_DIR` is set, Copyard uses that folder instead. The portable version
for Windows does this when you start it with `copyard-portable.cmd`: everything then stays in the
folder `data` next to it.

If you connect other devices, `device.key` is there as well. Whoever has this file can pass for this computer, so do not
give it away.

The files are not encrypted. Every program that runs under your account can read them, and a backup
of the folder contains your clips.

If the database gets damaged, Copyard puts it aside in a folder whose name starts with
`clips.damaged`, and starts a new one. That folder stays until you delete it.

Other apps sometimes need a clip as a file. Copyard makes these files in a folder of its own in the
temporary folder of your system. That is `%TEMP%\Copyard` on Windows and `/tmp/copyard-` with your
user name on Linux:

- When you open an image, your image viewer gets a copy of it. It is removed when the clip is erased
  or Copyard quits.
- When you drag a clip into a folder, or an image into any app, Copyard makes a file for it. The app
  may read it much later, so it stays for a day. If you let Copyard clear the history when it quits,
  the file goes then. A file that was changed in the meantime is never removed.

Copyard never makes such a file for a clip that looks like a password.

While Copyard imports the clips of another program, a copy of the database of that program can lie in
the temporary folder, too.

## What goes over the network

Your clips only go to devices that you connected yourself, see [below](#your-other-devices). Apart from that, Copyard
goes online for two things only, and only after you asked for them:

- **New versions.** “Check for updates” in the settings asks GitHub for the list of versions. Copyard
  asks once a day if you turn that on. The installer for Windows has a box for it, “Install new versions
  automatically”, which is checked until you clear it. With that, Copyard also downloads the installer of a
  newer version, checks it, and runs it while you do not use Copyard. Without that box and in every other
  copy, both are off at first. “Update now” does the same when you press it.
- **The list of words** that lets search find clips by what they mean. It is one file of 10 MB, and
  Copyard gets it when you press “Download”.

Both come from GitHub. It sees your internet address then, as every site does that you visit. Copyard
tells it nothing about you or your clips.

When you open a link or the page of a clip, your browser does that, and the site sees it as it sees
every visit.

## Your other devices

Nothing of this happens until you connect a device in the settings. Then your clips are the same on both, and on every
other device you connect.

- **What is sent.** Texts, images and links with their formatting, the name and the icon of the app they came from, the
  page, your titles, notes, pins and folders, and what you delete. The names of your devices, too.
- **What is never sent.** Text that Copyard recognizes as a password, a key or a card number, lists of copied files,
  your settings and your rules. Copyard recognizes common forms only, so do not rely on it for every secret.
- **Who can read it.** Only your devices. Each one has a key of its own, in the file `device.key`, and knows the keys of
  the others. What they say to each other is encrypted from one end to the other, in a way that is also meant to hold
  against future quantum computers.
- **How a device gets in.** It has to read the code that is on your screen, which is good for one device and only while
  the page is open, or you compare a number on both screens. Nobody can join otherwise.
- **How they find each other.** In your network, each device tells the others its key and its address (mDNS). Your
  devices also tell each other where they have reached the others. While you
  add a device, also its name. With “Everywhere” off, nothing leaves your network.
- **With “Everywhere” on,** servers of the [iroh](https://www.iroh.computer) project help when your devices are not in
  the same network. A device tells them its key and where it can be reached. If two devices cannot reach each other
  directly, these servers pass on what they say. They cannot read it, but they see the internet addresses, and when and
  how much is sent. You can name a server of your own in `settings.json`, as `relay` under `devices`.

A device that you remove gets nothing new, but it keeps what it has. If you lose one, remove it, and change the
passwords that were in clips Copyard did not recognize.

On the phone, the clips are in the private folder of the app, which other apps cannot open. They are left out of
the backup of Android. The keyboard of Copyard sends nothing you type anywhere. While it is the chosen keyboard, it keeps every copy, except
what its app marks as private. What else it does with your words:

- **Suggestions.** To guess what you mean, the keyboard counts the words you type and which of them follow each other.
  The counts stay on the phone, in the private folder of the app. It learns nothing from passwords, and nothing in
  fields whose app asks for that, such as a private tab of a browser. You can look at the words only you use, delete
  them, and turn the learning off.
- **Passwords.** What a password manager or Android offers for a field is shown over the letters, but those apps draw it
  themselves. Copyard does not get to know what it is.
- **Translation** is done on the phone, with the models Mozilla made for Firefox. Only when you ask for a language, its
  models are loaded from the page of Copyard at GitHub, which sees your internet address like every website.
- **A locked phone.** The keyboard is also there for the password on the lock screen. Then it has nothing but the keys: no
  clips, no words it has learned, and no way into its menu. Before the phone is unlocked for the first time after a start,
  it only knows how you want the keys to look.
- **Speaking.** The speech recognition of the phone listens, in most cases the one of Google. Copyard takes the one that
  works without the internet if the phone has it for your language. Otherwise, what you say can go to the maker of the
  speech recognition, as with any other keyboard. Copyard stores no sound.
- **GIFs and stickers** come from [KLIPY](https://klipy.com), but only after you have agreed. KLIPY gets what you search
  for and the language of the phone, and sees your internet address. It hears nothing else you type, and Copyard sends
  nothing that says who you are. It asks with the key you have got from KLIPY and entered yourself. Without one there are
  no GIFs, and nobody is asked. What you sent last is only remembered on the phone.

If you turn on “Save screenshots”, every new screenshot of the phone becomes a clip, also on your other devices. Android
has no permission for screenshots alone, so it asks for all pictures. Copyard only looks into the folder with the
screenshots, and only at those made after you turned it on.

You can lock the app and its keyboard with your finger, your face or the code of the phone. Then the widget shows no
clips, and Android shows nothing of the app in the list of open apps. The lock keeps others from looking; it does not
encrypt the clips once more.

## AI assistants

An assistant on your computer, such as Claude Code or Cursor, can ask Copyard for clips. This is off
until you turn it on, and you can limit it to some folders. Copyard hands the clips to the assistant
on your computer and does not send them anywhere itself. The assistant usually sends what it reads to
the company that runs it.

Assistants never get clips that Copyard hides because they look like a password or a key, or clips
from apps on the ignore list. A picture stays hidden from them until Copyard has read the words in
it, unless you turned that off. With a clip they get the address of the page it came from.

They can add clips only if you allow that too, and they can never change or delete one. A text that
you have already only moves to the top, and gets their title and folder if it has none.

The settings show the last 50 visits: the name of the assistant, when it came, how much it searched
and which clips it read. That list is in the file `assistants.json`. It has the numbers of the clips,
not their text.

## While you share your screen

Whoever sees your screen in a video call also sees the panel when you open it. The settings of the
panel have a switch against that, for Windows: the panel, the island and the clips you keep on the
screen are then missing in shared screens, recordings and screenshots. You still see them yourself.
Windows does this for Copyard, from Windows 10 version 2004 on, and it cannot stop a camera that
looks at your monitor.

## How long clips are kept

Copyard keeps the newest 5,000 clips and up to 2 GB. In the settings you can change both, set a
number of days, or clear the history whenever Copyard quits. None of this removes clips that are
pinned or in a folder. When you unpin a clip or take it out of its folder, its time starts again.

Copyard also quits when the computer shuts down. After a crash or a power cut it clears the history
when it starts again.

When you delete a clip, it disappears from every list but can be brought back for a while. Copyard
erases it from the disk later, for example the next time it starts.

## Erase everything

1. Quit Copyard, for example from its icon in the notification area or menu bar.
2. Delete the folder from the table above.

The Windows uninstaller offers to do this for you. On macOS and Linux, removing the app leaves the
folder where it is, and also the entry that starts Copyard at login. If you turned that on, turn it
off in the settings before you remove the app.

Copies in backups are not erased, and special tools can sometimes bring back deleted files.

## Private marks

There is no common standard for "do not record this". Copyard follows these marks:

| System | Mark |
| --- | --- |
| Windows | the clipboard formats `ExcludeClipboardContentFromMonitorProcessing` and `Clipboard Viewer Ignore`, and `CanIncludeInClipboardHistory` with the value 0 |
| macOS | the pasteboard types `org.nspasteboard.ConcealedType`, `org.nspasteboard.TransientType` and `org.nspasteboard.AutoGeneratedType`, and a few older ones such as `com.agilebits.onepassword` |
| Linux | the clipboard format `x-kde-passwordManagerHint` with the value `secret` |

You can turn this off in the settings.
