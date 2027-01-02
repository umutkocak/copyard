# How Copyard works inside

Copyard is a program for computers and an app for Android. The code is split into five crates, so that most of it can
be tested without a window and without a real clipboard.

| Crate | What it does | What it must not do |
| --- | --- | --- |
| `copyard-core` | Knows what a clip is. Stores, searches, recognizes and changes clips, and suggests folders for them. | Draw anything or call the operating system. |
| `copyard-platform` | Talks to the operating system: clipboard, shortcuts, pasting, tray, text recognition, starting at login. | Decide what happens with a clip. |
| `copyard-sync` | Finds the other devices of the user, connects them, and carries what they tell each other. | Decide which change wins. The core does that. |
| `copyard` | The app for computers: windows, and the code that connects the others. | Contain code for one system that belongs in `copyard-platform`. |
| `copyard-mobile` | The core and the connection behind a few functions, for the Android app in `android`. | Draw anything. |

`copyard-platform` has the same functions on every system. The modules in `src/` say what can be
done, and `windows/`, `macos/` and `linux/` do it.

The interface is drawn with GPUI, which is pinned to an exact version. `third_party/` contains copies
of two of its crates with small changes, so all of them have to be updated together.

## From a copy to the list

```mermaid
flowchart LR
    apps[Other apps] -->|copy| watcher[Clipboard watcher]
    watcher -->|formats and source app| worker[Clip thread]
    worker -->|write| store[(Database and image files)]
    worker -->|what changed| ui[Interface]
    store -->|read only| ui
    ui -->|changes| worker
    ui -->|write the clip, then paste| apps
```

1. The **watcher** notices that something was copied. Windows and Linux report it. macOS does not, so
   Copyard looks there a few times a second. The watcher checks the private marks and the ignore list
   first, and reads only the formats that are turned on.
2. The **clip thread** stores the copy. It works out what kind of content it is, whether the same
   content is already there, and whether it looks like a secret. An image gets a small preview.
3. The **interface** hears that something changed and reads the rows it shows.

Pasting goes the other way. The app writes every stored format to the clipboard, brings back the
window that was in front before, and presses the paste keys for you. The watcher ignores what Copyard
writes itself.

A clip can also be dragged out of the panel. The panel steps aside, and the program under the pointer is
offered the same formats. A folder is offered a file instead, which is written only when it asks for
it. If a program takes no drops, Copyard pastes the clip there.

## Threads

| Thread | What it does |
| --- | --- |
| Interface | Draws and handles input. It never waits for the disk to be written or for another app. When the panel opens, it gives the first pictures a few milliseconds to be ready. When Copyard quits, it gives the clip thread a few seconds to finish. |
| Clip thread | The only one that writes to the database, one change after the other. |
| Threads of `copyard-platform` | Watch the clipboard and wait for shortcuts, the tray and a second start of the app. They call back from their own thread, and the app passes the news on. On macOS the tray has to live on the interface thread. |
| Background tasks | Everything slow: writing to the clipboard, pasting, finding text in images, looking for copied files. |

There are two connections to the database: one that writes, on the clip thread, and one that only
reads, for the lists. SQLite's WAL mode lets both work at the same time.

## What is on the disk

Clips are in one SQLite database. Large content, such as images, is in files next to it. A damaged
database is put aside, and the panel says so. [privacy.md](privacy.md) says where the folder is and
what is in it.

The settings are a JSON file that you can read and edit. Backup, sync and virus programs hold files
for a moment, so Copyard tries again when it cannot read or replace this one, and says so in the
settings if a change takes longer to save. It never writes over settings that it could not read. It
begins with the defaults then, deletes no clips, and takes over the file as soon as it can be read. If
you change a setting before that, the old file is put aside as `settings.old.json`. A broken file is
put aside as `settings.broken.json`.

## Suggesting folders

What the app shows as folders is called groups in the code.

Rules come first. If a new clip matches a rule you wrote, it goes into the folder of that rule.

If no rule matches, Copyard compares the clip with the ones you put into folders by hand: the app,
the web site and the words they have in common. The result is a suggestion. Copyard follows it
without asking only if you turned that on. Clips that look like a secret are left out of all this.

## Groups that make themselves

Folders learn from what someone puts into them, so on the first day there is nothing to learn from. The groups
in the panel, called topics in the code, need nothing. `topics.rs` looks at the words of a clip, the site and the
app it is from, and its kind, and adds up what speaks for each of 14 topics. What it knows is a list of plain
words in seven languages, `topics/topics.txt`.

A clip gets a topic only if one is clear and well ahead of the next. Otherwise it stays without one, because a
wrong group is worse than none. On 300 examples that somebody else had written, 94 % of the clips in a group
were in the right one, about 60 % of those with a topic were found, and none without a topic was in a group.
`cargo run --package copyard-core --example topics` measures that for a list of your own.

The clip thread does this for every new clip, and for older ones after an update, a hundred at a time while
nothing else is to do. The number of the topic is stored with the clip. Clips that look like a secret have none.

## Finding by meaning

An optional file of word vectors tells Copyard which words are close to each other, in English and
Turkish. It is made by `tools/word-vectors` and has 10 MB. With it, a search that finds nothing goes on
to clips about the same thing, and folders are suggested by meaning, too. Both work without it, only
less far.

Searching takes one or two milliseconds and happens on a background task. What it finds is a guess, so
the panel shows it under a heading that says so, and only when no clip has the words themselves.

## The same clips on several devices

Every device has all clips, and no device is the main one. `store/sync.rs` in the core decides what that means, and
knows nothing about networks:

- A clip is known by the hash of its content. What was copied on two devices is one clip.
- Triggers in the database note every change, whatever part of the app made it. Each change gets the next number of
  this device. Another device asks for everything after the last number it knows.
- Life, pin, words and folder of a clip each have the time of their last change, and the later change wins. The time
  is never earlier than any time the device has heard of, so a wrong clock does no lasting harm. That is why all
  devices end up with the same, in whatever order they hear of things and whoever told them.
- What the user deletes is deleted everywhere. What the limits of the history erase is only gone on that device.
- Folders with the same name at the same place are the same folder when devices meet for the first time.

While no device is connected, the triggers do nothing and the tables are empty.

`copyard-sync` carries the messages. It uses [iroh](https://www.iroh.computer), which connects devices by their
public keys over QUIC. One thread does everything, and it exists only while there is another device or one is being
added. The devices tell each other the number of their last change; whoever is behind asks for the changes, and then for
the contents it does not have, the newest first. Nothing is asked for twice.

A new device gets in with a ticket, which has the key, the addresses and a secret that is good once. Or both show a
number: it is made from both keys and a random part of each side, and the side that asks is bound to its part before it
sees the other one, so nobody in between can try until the numbers match.

## The Android app

`android` has the app in Kotlin with Jetpack Compose. It asks `copyard-mobile` for everything in JSON, through one
function, so a new request needs no new function on both sides. What a card shows is decided by `face.rs` in the
core.

Android shows the clipboard only to the app in front and to the chosen keyboard. So clips come in when Copyard opens,
through Share, from the menu of a selected text, from a tile in the quick settings, and all the time while the keyboard
of Copyard is the chosen one. The phone talks to the other devices while somebody looks at the clips, and for a moment
after something was saved. Nothing runs in the background otherwise.

The keyboard is in the folder `keyboard`. `Layouts.kt` says which keys there are and where, `Fingers.kt` turns touches
into what they mean, and `Pad.kt` draws the keys. One place looks after all fingers, because whoever types fast has the
next one down before the last one is up. Android gives a keyboard no say in who comes next, so Copyard remembers which
one was chosen before it. It goes back there after a clip, unless somebody has typed with it, because then it is the
keyboard of the user.

The guesses over the letters come from `words.rs` in `copyard-mobile`. It has a list for each language with the words,
how likely they are, and which words often follow one or two others. `tools/words/make.py` counts them in the subtitles
of films and in the sentences of Tatoeba. What the user types is counted on top of that. A list is a few megabytes, and it leaves the
memory when the keyboard closes.

Turkish has more forms than that text, so `tools/words/counted.py` adds words that OPUS has counted in the web and in more
films. `tools/words/more.py` adds those of `tools/words/more/`, which are written by hand, with their Turkish endings.

`glide.rs` reads a word out of the way of a finger over the letters. It lays that way on the lines between the letters of
every word that begins and ends near the same keys, where it costs least, and asks `words.rs` how likely the word is at
this place. Words with the same beginning share the work, so that it takes a few milliseconds. How much each thing
counts was measured with the swipes of [swipe.futo.org](https://swipe.futo.org), which are free under the MIT license.
Nothing of them is in the app.

`translation.rs` runs the models of Firefox with [fxtranslate](https://crates.io/crates/fxtranslate).
`tools/translation/make.py` writes the list of the models, with their size and their hash.

`Frame.kt` decides where the keyboard stands. A floating one has a window as large as the screen, and tells Android that
only the panel takes touches.

The keyboard also runs on the lock screen, and before the phone is unlocked for the first time. `Phone.kt` says whether
it is locked. Then only the keys are shown, and `CopyardApp.kt` opens the clips and the settings once Android lets it. How
the keys look is copied to the storage that can be read before.

What a password manager has for a field comes through `Autofill.kt`. The keyboard says how large and in which colors a
suggestion should be, and makes room for it. The other app draws it, and Android keeps the text from the keyboard.

Screenshots come in through `Shots.kt`. Android starts a job when there is a new picture, even while Copyard is closed, so
nothing has to run or wait for it.

`Tools.kt` lists what the keyboard can do besides typing, and the user decides what of it is in the bar. Emojis,
stickers, GIFs and emoticons are pages of one panel, `Picker.kt`. A sticker for a messenger is a moving WebP of 512 by
512 points. Android cannot write one, so `Stickers.kt` leaves the pictures as they are and only changes the lines of the
file that say where they stand.

`Themes.kt` has the looks of the keyboard. A color theme is made from one hue, for the light and the dark look.

The emojis are in `res/raw/emoji.txt`, and their names in `emoji_<language>.txt`. `tools/emoji/make.py` makes both from
the lists of Unicode.

## Liquid Glass

What is behind the panel comes from the system: the compositor of Windows and the views of macOS blur it. Since
version 26, macOS also has a view that bends light, and Copyard uses that one if it is there.

Windows has nothing like it. With “Liquid Glass” turned on, Copyard takes a picture of what is behind the
panel while it draws the panel, and `ui/lens.rs` works out what one sees through each pane: frosted
everywhere, and bent by Snell's law along the round edge, where light collects. Letters behind the glass
become colors that flow around the edge, so nothing there gets in the way of the text on the panel. The
picture is made small at once, and only the edges are drawn with all of their pixels. This happens once for
each pane, on another thread, as soon as the pane stands still. Until then, and again when the panel is moved
or stays open for long, the glass of the system shows, which is alive and costs nothing. While the panel is
closed, nothing of this exists. The optics follow [liquid-rust](https://github.com/al1h3n/liquid-rust).

## While nobody looks

Copyard is hidden almost all of the time, so that is when it has to cost nothing. No timer runs, and the thread
that draws sleeps. A few seconds after the panel closes, `memory::trim` gives memory back. On Windows most of it
belongs to the graphics driver: hidden windows give up their pictures, which the next opening makes again, and
the driver is asked twice for what it keeps, because it lets go only when the graphics card is done. Our copies
of two GPUI crates in `third_party` do that part. What remains is what the driver takes for any program that
draws with the graphics card.

## New versions

Copyard asks for the list of releases on GitHub when someone presses “Check for updates”, and once a
day if they turned that on. It compares the tags with its own version. The answer stays in the folder
`updates`, so the next start knows about a new version without asking again.

A copy that the Windows installer put there can update itself. Copyard downloads the new installer,
compares it with the checksum that GitHub gives for the file, and starts it without questions. Then
Copyard quits, and the installer starts the new version. Every other copy only opens the page of the
release, because a package manager or the user put it where it is.

If the user wants that, the same happens without them: Copyard waits until nothing was copied for five minutes
and none of its windows is open. It notes which version it tries. If that one does not get here, it is not tried
again, or Copyard would end and start for ever.

## Languages

Every text of the interface is written in English in the code, inside of `t!`. For each other language a file in
`crates/copyard-core/locales` says what it is there, and what it lacks stays English. A test compares the files
with the code. The terminal, the MCP server, the log and exported files stay English, because programs read them.

All downloads go through the `curl` of the system. It brings the certificates and the proxy settings of
the computer with it. Only `copyard-sync` has network code of its own.

## The terminal and assistants

`copyard search invoice` and its relatives run without the interface. They open the database for
reading, print, and end, whether Copyard is running or not. What has to reach the running Copyard,
such as `copyard copy 12`, goes to it as a message, on the same way as a second start.

On Windows a program is made either for the console or for windows. `copyard.exe` is made for windows,
so a console does not wait for it. The small program `copyard-cli.exe` is made for the console and is
installed as `copyard.com` next to it. A console finds that one first when someone types `copyard`.
Orders for the panel are passed on to `copyard.exe`.

`copyard mcp` speaks the Model Context Protocol over its input and output. An assistant starts it, and
it reads the settings again for every request, so turning assistants off works at once. What an
assistant may see is decided in one place, `Access` in the core.

## The guide

The guide in the settings is drawn, not filmed. Every chapter in `settings/guide` is a function that turns
a moment into a drawing. So its pictures are sharp at any size, have the colors of the theme and the
shortcuts of the user, and need no files. They play twice and then stand still, because nothing should
move for long beside somebody who reads. The moving pictures in the README come from the same functions.

## What differs between systems

| | Windows | macOS | Linux with X11 | Linux with Wayland |
| --- | --- | --- | --- | --- |
| Pastes for you | yes, but you press Ctrl+V in windows that run as administrator | after you allow it in System Settings | yes | no, you press Ctrl+V |
| Global shortcuts | yes | yes | yes | if the desktop offers them to apps |
| Knows which app a clip came from, and can ignore apps | yes | yes | yes | no |
| Takes screenshots | yes | no | yes | no |
| Reads the text in images | yes | yes | no | no |
| Leaves the panel out of shared screens | yes | no | no | no |
| Drags a clip out of the panel | yes | no | no | no |
| Types a clip out letter by letter | yes | no | no | no |
| Icon with a menu | yes | yes | yes, on GNOME with an extension | yes, on GNOME with an extension |

What a system cannot do is not offered there: no button, no shortcut, no page in the settings. The
parts of `copyard-platform` say so themselves with `is_available`.

Wayland keeps apps apart from each other on purpose. Where a global shortcut does not work, people
can add one in the settings of their desktop that runs `copyard`: a second start only opens the
panel of the first.

On Wayland an app cannot say where its window goes, what it stays above, or where the pointer is. A
panel that opens next to the pointer needs all three. So Copyard shows its windows through X11 there
too, which every large Wayland desktop still offers to apps. Only the clipboard and the shortcuts go
through Wayland and the desktop portal. Without an X11 display Copyard says so and does not start.

On an X11 desktop without a compositor nothing shines through a window, so the space around the panes
would be black. Copyard cuts its windows to the shape of the panes there and draws a fine line in place
of the shadow.

## Rules that hold everywhere

- The content of a clip never goes into a log, an error message or the network.
- Nothing goes online unless the user asked for it. [privacy.md](privacy.md#what-goes-over-the-network)
  names every case.
- The kind of a clip, such as text, link or image, is stored as a number. These numbers never change
  their meaning.
