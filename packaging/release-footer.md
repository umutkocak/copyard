## Before you install

These files are not signed, because the project has no signing certificates yet. Your
system will say that it does not know who made them.

- **Windows:** when "Windows protected your PC" appears, choose **More info**, then **Run
  anyway**. With Smart App Control turned on, Windows may refuse to start Copyard at all.
- **macOS** (13 or later): open Copyard once and click **Done** in the warning. Then open
  **System Settings**, **Privacy & Security**, scroll down and choose **Open Anyway**. When you
  paste for the first time, macOS asks whether Copyard may do that. It asks again after every
  update, because it treats each unsigned version as a new app.
- **Linux:** the packages are for x86-64 systems with glibc 2.35 or later. The AppImage has to be
  marked as executable first, in its properties or with `chmod +x`. On Wayland, apps
  cannot press keys for you, so you paste a chosen clip with Ctrl+V. If the shortcut does not
  work on your desktop, add one in its settings that runs `copyard`.
- **Android** (10 or later): the phone asks whether your browser or file manager may install apps.
  Allow that, and if Play Protect does not know Copyard, choose **Install anyway**. To update, install
  the new file over the old one. Your clips stay.

You can check that a file was built by this repository and was not changed on the way:

```sh
gh attestation verify <file> --repo umutkocak/copyard
```

The Android app is signed on the computer of its maker instead. `apksigner verify --print-certs` shows the SHA-256 digest
`1ad5a270e9a2ad8882e2bd7c809476fb28160f9f8b4feaf49a8c5ba13467fac1`.

That needs the [GitHub CLI](https://cli.github.com). `SHA256SUMS` has the checksums of all
files.
