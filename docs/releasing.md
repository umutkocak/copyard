# Making a release

A release starts with a tag. The workflow in `.github/workflows/release.yml` builds every package
and puts them into a draft on GitHub. Only people who can write to the repository see the draft until
it is published.

## Steps

1. **Choose the number**, as described [below](#which-number-comes-next).
2. **Change the version** in `Cargo.toml`, under `[workspace.package]`, and run
   `cargo update --workspace` so that `Cargo.lock` follows.
3. **Finish the changelog.** In `CHANGELOG.md`, rename "Unreleased" to the version and the date, such
   as `## [0.2.0] - 2027-03-31`, and add a new empty "Unreleased" above it. At the end of the file,
   give the version a link to its release. The text of the section becomes the text of the release.
4. **Merge that** as a pull request and wait until CI has passed on `main`.
5. **Try the packages.** On the Actions page, start the "Release" workflow by hand. It builds
   everything but makes no release. Download the packages from the finished run and test at least one
   for each system you have.
6. **Tag the commit** on `main` and push the tag:

   ```sh
   git tag -a v0.2.0 -m "Copyard 0.2.0"
   git push origin v0.2.0
   ```

   The workflow stops if the tag and the version in `Cargo.toml` differ, or if the changelog has no
   section for the version.
7. **Sign the Android app.** The workflow builds it without a signature, because the key that signs it is not on GitHub.
   `packaging/android/sign.sh <run> <folder> 0.2.0` signs it on your computer and puts it into the draft. `<run>` is the
   number of the workflow run, as `gh run list --workflow release.yml` shows it.
8. **Check the draft** on the [releases page](https://github.com/umutkocak/copyard/releases): the
   notes, the ten packages and `SHA256SUMS`. Then publish it as the latest release. The links in the
   README and on the web page always lead to the files of the latest one.

If something is wrong with the draft, delete it and the tag, fix the problem and tag again. Once a
release is public, leave its files alone and make a new version instead.

## Which number comes next

Copyard follows [Semantic Versioning](https://semver.org). What people build on, and what therefore
decides about the number, is this: the commands of `copyard` in a terminal and what they print, the
tools of the MCP server, the names in `settings.json`, and the file that an export writes.

| What has changed since 0.1.4 | Next version |
| --- | --- |
| Fixes, more speed, a better look, a small addition | 0.1.5 |
| New features that are worth telling people about, or a change that breaks something people build on | 0.2.0 |
| What will be 0.2.0, for people who want to try it first | 0.2.0-rc.1 |

Version 1.0.0 is the promise to keep what people build on. From then on, only a new first number may
break it, new features raise the second number, and fixes raise the third.

Not every change is a release:

- **Features are collected.** They wait under "Unreleased" until they make a version that people are glad
  to install. One feature alone is seldom a reason for a new minor version.
- **Fixes do not wait** if they stop people from working or put their clips at risk. Small ones go
  together into one patch.
- **What nobody notices in the app** goes out with the next release: tests, documents, CI, and most
  updates of crates. The web page needs no release at all.

## The packages

| File | What it is |
| --- | --- |
| `Copyard-windows-x64-setup.exe` | Installer for the current user. It needs no administrator rights. |
| `Copyard-windows-x64.msi` | For all users of a computer, and for people who look after many of them. |
| `Copyard-windows-x64-portable.zip` | The program without an installer. It can keep its data next to itself. |
| `Copyard-macos-universal.dmg` | The app for Apple silicon and Intel, in a disk image. |
| `Copyard-linux-x64.AppImage` | One file that runs on most distributions. |
| `Copyard-linux-x64.deb` | For Debian, Ubuntu and related systems. |
| `Copyard-linux-x64.rpm` | For Fedora, openSUSE and related systems. |
| `Copyard-linux-x64.tar.gz` | The bare files, with instructions. |
| `Copyard-android-arm64.apk` | The app for Android 10 and later. |
| `Copyard.mcpb` | Lets AI assistants find the Copyard that is installed. The same file for all systems. |

The names have no version in them, so that
`https://github.com/umutkocak/copyard/releases/latest/download/<name>` always is the newest file. The
README and the web page link to these addresses.

Copies of Copyard that look for a new version read the list of releases. They rely on three things, so
keep them as they are: the tag is `v` and the version, the installer has the name in the first line of
the table, and GitHub shows a checksum for the file. Drafts and pre-releases are not offered to anyone.

Before the workflow passes the packages on, it installs those for Windows and Linux, asks each copy for
its version and removes them again. The scripts for that are `packaging/windows/try.ps1` and
`packaging/linux/try.sh`.

The scripts that make them are in `packaging/`, one folder for each system. You can run them on your
own computer; the first lines of each script say how. All packages contain the licenses of the
crates and icons that Copyard uses, collected by `packaging/licenses/collect.sh`.

When a release is published, `.github/workflows/mcp-registry.yml` tells the
[MCP registry](https://registry.modelcontextprotocol.io) about it, where assistants look for servers.

## Not signed yet

Copyard has no signing certificates, so systems treat it as a program from an unknown source:

- **Windows** shows "Windows protected your PC". People can go on with "More info" and "Run anyway".
  Where Smart App Control is turned on, Windows may refuse to start Copyard, and it has no
  exceptions for single apps.
- **macOS** refuses to open the app at first. People have to allow it in the system settings, under
  "Privacy & Security". The app carries an ad-hoc signature, which Apple silicon needs to run it
  at all but which says nothing about who made it. It also changes with every build, so macOS asks
  again after each update whether Copyard may paste.
- **Linux** does not check who made the packages.

The release notes tell people this in plain words. The text is in `packaging/release-footer.md`. The table
with the downloads above the changes is in `packaging/release-header.md`.

Ways to change it:

- For Windows, [SignPath Foundation](https://signpath.org) signs open-source projects free of charge,
  under its own conditions. Certificates can also be bought.
- For macOS, notarization needs a paid membership in the Apple Developer Program. The app then has to
  be signed with a Developer ID certificate, with the hardened runtime turned on, in
  `packaging/macos/package.sh`. After that, take the line about "Open Anyway" out of the picture in
  `packaging/macos/images`.

## The key of the Android app

Phones only install an update that is signed with the same key as the version they have. If the key is lost, everybody has
to remove the app and its clips to get a new version. So keep a copy of the file and its password away from the computer
you work on.

## The list of words

The file with which search finds by meaning has a release of its own with the tag `words-1`. Its address
and its checksum are in `crates/copyard/src/model/words.rs`. To make the list again, follow
[tools/word-vectors](../tools/word-vectors). A new list gets a new tag, such as `words-2`, because older
versions of Copyard still ask for the one they know.

Publish it by hand, with the file `NOTICE` next to it, and do not mark it as the latest release.

## Check a download

Every file has an attestation, which proves that this repository's release workflow built it. To
check it with the [GitHub CLI](https://cli.github.com):

```sh
gh attestation verify Copyard-linux-x64.AppImage --repo umutkocak/copyard
```

The Android app is signed after the workflow, so it has no attestation. Its signature says who made it: `apksigner verify
--print-certs Copyard-android-arm64.apk` has to show the SHA-256 digest
`1ad5a270e9a2ad8882e2bd7c809476fb28160f9f8b4feaf49a8c5ba13467fac1`.

To check only that the download is complete, compare it with `SHA256SUMS`:

```sh
sha256sum --check --ignore-missing SHA256SUMS
```

On macOS, write `shasum -a 256` instead of `sha256sum`. In PowerShell, `Get-FileHash` prints the
checksum of a file.

## What is pinned, and where

Dependabot opens pull requests for crates and actions every week. It does not know about these:

| What | Where | Remember |
| --- | --- | --- |
| GPUI | `Cargo.toml` and the two crates in `third_party` | All change together. Copy the new crates and apply the changes from their READMEs again. |
| Runner systems | `runs-on` in `release.yml` | The Linux build uses the oldest Ubuntu that GitHub offers, because the packages do not run on systems with an older glibc than that. If it changes, change the version in `packaging/release-footer.md` too. |
| cargo-about | `release.yml` | It collects the licenses. Change the address and the checksum together. |
| Inno Setup | `release.yml` | It makes the installer for Windows. The same: address and checksum. |
| WiX 3 | `release.yml` | It makes the `.msi`. The same. Newer versions of WiX ask people who earn money for a fee, and they read another format. |
| AppImage runtime | `packaging/linux/package.sh` | The same: address and checksum. |
| Oldest macOS | `MACOSX_DEPLOYMENT_TARGET` in `release.yml` | It also goes into the app's `Info.plist`. `packaging/release-footer.md` names it too. |

Rust itself is not pinned: `rust-toolchain.toml` asks for the newest stable version. If CI fails on
code that nobody touched, a new Rust version has probably brought a new lint.

## Once, when the repository is new

These settings are not in the code. An owner of the repository has to turn them on:

- **Advanced Security:** private vulnerability reporting, which `SECURITY.md` and the issue forms link
  to, and Dependabot alerts.
- **Rules for `main`:** changes only through pull requests, with the check "CI passed" required.
- **Pull requests:** only squash merging, with the title of the pull request as the default message.
- **Releases:** release immutability, so that nobody can change the files of a published release.
- **Labels:** run `bash .github/labels.sh` once.
- **Description and topics:** run `bash .github/about.sh`, now and after every change of the texts in it.
- **Social preview:** upload `docs/images/social.png` in the settings of the repository. It is what other
  sites show next to a link.
- **Pages:** choose "GitHub Actions" as the source. The workflow in `.github/workflows/pages.yml` then
  publishes the web page from the folder `site`.
