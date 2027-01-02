# Contributing to Copyard

Copyard is written in Rust. Its interface uses [GPUI](https://github.com/zed-industries/gpui),
but you can help without knowing GPUI: most of what Copyard does with a clip lives in a crate
that has no interface.

Bugs and ideas go into the [issues](https://github.com/umutkocak/copyard/issues). They are
public, so do not paste private clips there. Report security problems [in private](SECURITY.md).
Everyone who takes part follows the [code of conduct](CODE_OF_CONDUCT.md).

## Build it

Install [rustup](https://rustup.rs). The first `cargo` command in this folder then downloads the
Rust version that `rust-toolchain.toml` asks for. You also need the tools of your system:

**Windows.** [Visual Studio or its Build Tools](https://visualstudio.microsoft.com/downloads/)
with the "Desktop development with C++" workload, which includes the Windows SDK.

**macOS.** Xcode. The Command Line Tools alone are not enough, because GPUI compiles shaders for
Metal. If `xcrun --sdk macosx metal --version` reports an error, run
`xcodebuild -downloadComponent MetalToolchain`. Or do without that download and add
`--features copyard/runtime-shaders` to the commands below. The Mac then compiles the shaders itself
when a new build starts for the first time.

**Linux.** A C compiler and a few libraries. To run Copyard you also need a Vulkan or OpenGL driver,
which most desktops have.

```sh
# Debian, Ubuntu
sudo apt install build-essential pkg-config libfontconfig-dev libwayland-dev libxcb1-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libvulkan1

# Fedora
sudo dnf install gcc pkgconf-pkg-config fontconfig-devel wayland-devel libxcb-devel \
  libxkbcommon-devel libxkbcommon-x11-devel vulkan-loader

# Arch
sudo pacman -S --needed gcc pkgconf fontconfig wayland libxcb libxkbcommon libxkbcommon-x11 \
  vulkan-icd-loader
```

Then:

```sh
git clone https://github.com/umutkocak/copyard
cd copyard
cargo run --package copyard
```

Only one Copyard runs at a time. If you use an installed one, quit it first; otherwise your build
only opens the panel of the other one and ends.

Your build uses the same clips and settings as an installed Copyard. Set `COPYARD_DATA_DIR` to
give it a folder of its own:

```sh
COPYARD_DATA_DIR=target/data cargo run --package copyard
```

```powershell
$env:COPYARD_DATA_DIR = "target/data"
cargo run --package copyard
```

On a Mac, `COPYARD_PASTEBOARD` gives it a clipboard of its own as well. Any name will do.

### The Android app

You need the Android SDK with its NDK, a JDK (17 or newer), and two more targets for Rust:

```sh
rustup target add aarch64-linux-android x86_64-linux-android
android/build-core.sh --debug arm64-v8a   # or x86_64 for the emulator of a PC
cd android && ./gradlew installDebug
```

`android/build-core.sh` has to run again after a change in Rust. To try the phone with a second device, run
`cargo run --package copyard-mobile --example peer -- target/peer`: it prints a code to connect with and copies every line
you type.

## Where things are

| Folder | What is in it |
| --- | --- |
| `crates/copyard-core` | What a clip is, how clips are stored, searched, recognized and changed, how folders are suggested, and the settings. No interface, no calls to the operating system. |
| `crates/copyard-platform` | Everything Copyard asks of the operating system: clipboard, shortcuts, pasting, tray, text recognition. The code for each system is in `windows/`, `macos/` and `linux/`. |
| `crates/copyard-sync` | The connection between the devices of one user. |
| `crates/copyard` | The app for computers: its windows and what happens in them. |
| `crates/copyard-mobile` | What the Android app needs of the crates above. |
| `android` | The Android app, in Kotlin. |
| `third_party` | Two crates of GPUI for Windows with small changes. The README in each folder lists them. |
| `tools/word-vectors` | Makes the optional file that helps to suggest folders. It is not part of the app and is built on its own. |
| `packaging` | The scripts that make the installer and the other packages. |
| `site` | The web page. `sh site/build.sh out` puts it together in the folder `out`, where you can open it. |
| `docs` | [How the parts work together](docs/architecture.md), [what is stored](docs/privacy.md) and [how a release is made](docs/releasing.md). |

## Check your change

CI runs the same three commands, the last two on Windows, macOS and Linux:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --features copyard/snapshots
```

Without that feature, the tests that open the panel and the settings are left out.

If you only changed `copyard-core`, start with `cargo test --package copyard-core`. It does not
build GPUI, so it is much quicker.

The tests of `copyard-platform` copy and paste:

- On Windows and macOS they use a clipboard of their own and leave yours alone.
- On Linux, give them a display of their own. `xvfb-run` comes with the package `xvfb`, on Fedora
  `xorg-x11-server-Xvfb` and on Arch `xorg-server-xvfb`:

  ```sh
  env -u WAYLAND_DISPLAY xvfb-run --auto-servernum cargo test --workspace --features copyard/snapshots
  ```

If you changed how something looks, draw the interface into PNG files and compare them with the
ones from before your change. This works on Windows and macOS, without opening a window:

```sh
cargo run --package copyard --features snapshots -- --snapshots target/snapshots
```

If your change shows in the pictures of the README, draw them again with `python docs/images/draw.py`. The
web page uses the same pictures.

If you added or updated a crate, run `cargo deny check`. It comes from
[cargo-deny](https://github.com/EmbarkStudios/cargo-deny) and checks licenses, known security
problems and where crates come from.

## Translate Copyard

The code says everything in English. For each other language there is one file in
`crates/copyard-core/locales`, with the English text on the left and the translation on the right. A text that is
missing there stays English, so a language can grow bit by bit. No knowledge of Rust is needed to improve one.

- What stands in braces, such as `{folder}`, is filled in later. Keep it, and put it where your language wants it.
- `word | place` is a word that means something else in another place. Only translate the word.
- `{n} clip` is a number with a noun. Languages with several plural forms write
  `{ "one": "…", "few": "…", "many": "…", "other": "…" }`.
- Keep it as short as the English text. Many of these stand on buttons.

`cargo test --package copyard-core --test translations -- --nocapture` lists what is missing and finds broken places.
To see a language in pictures, set `COPYARD_LANGUAGE` to its code and draw the snapshots as described above.

A new language also needs a line in `LANGUAGES` in `crates/copyard-core/src/lang.rs`, a file in
`packaging/windows/languages` for the installer, and a README in `docs/readme`.

What a clip is about is told by the words in `crates/copyard-core/src/topics/topics.txt`. Words for your language are
welcome there, too.

## Rules for the code

- Never log, print or send what is in a clip, not even a part of it. Think of error messages too.
- No network access that the user did not ask for.
- `copyard-core` stays free of interface code and system calls. A new system call belongs in
  `copyard-platform`, behind a function that exists on every system.
- A new dependency needs a reason. Give it in the pull request.
- When you fix a bug, add a test that fails without the fix, if a test can show it.
- A comment says why the code is the way it is. What it does should be clear from the code.
- Text in the app and in the documents is short, plain English.

## What happens to a pull request

1. For anything larger than a small fix, open an issue first and wait for an answer, so that you do
   not work for nothing.
2. Keep to one topic. Say what changes, why, and on which systems you tried it.
3. Add a line to `CHANGELOG.md` under "Unreleased" if people who use Copyard will notice the change.
4. CI has to pass. On your first pull request here it only starts after the maintainer allows it.
5. The maintainer reads every change and may ask for others. There is one maintainer, so this can
   take some days. If you hear nothing for a while, write a comment.
6. The pull request becomes one commit on `main`, and its title becomes the commit message. Titles
   follow [Conventional Commits](https://www.conventionalcommits.org): a type, a colon and what
   changes, such as `fix: keep the panel on the screen`. The usual types here are `feat` for
   something new, `fix`, `perf`, `docs`, `refactor`, `test`, `build`, `ci` and `chore`. If a change
   breaks something people build on, put a `!` before the colon.

Your contribution is licensed under the [Apache License 2.0](LICENSE), like the rest of Copyard.
Section 5 of the license says so, and there is nothing to sign. Only send work that you are allowed
to give away under that license, and say where it comes from if it is not your own.

## A good first contribution

Copyard is developed on Windows 11. CI builds and tests the code for macOS and Linux, but that code
has had little use on real desktops. No automatic test can tell whether a paste arrives in the
right app, whether a shortcut works on your desktop or whether the panel looks right. So if you use
macOS or Linux: work with Copyard for a day and report what breaks. That helps more than most code.

Other good places to start:

- issues with the label
  [good first issue](https://github.com/umutkocak/copyard/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22);
- something that is recognized wrongly: a link, a color, a programming language, a password. The
  rules and their tests are in `classify.rs` and `secrets.rs` in `crates/copyard-core/src`;
- a sentence in these documents that you had to read twice.
