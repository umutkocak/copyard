# Security

A clipboard history holds private things: messages, addresses, sometimes a password. If you find a
way to get at them, we want to know.

## Report a problem

Open a [private report](https://github.com/umutkocak/copyard/security/advisories/new) on GitHub.
Only the maintainers can read it. Please do not open a public issue, and do not include real clips.

Write down which version and system you use, what someone could do, and how to repeat it.

Copyard has one maintainer, so an answer can take some days. We talk about the fix in the report,
release it, and then publish the report. It names you, unless you would rather not be named.

## Supported versions

Only the [newest release](https://github.com/umutkocak/copyard/releases/latest) gets fixes. Please
check that the problem is still there.

## What Copyard does for you

- It runs with the rights of your user account and never asks for administrator rights.
- It does not go online. What you copy never leaves your computer.
  [docs/privacy.md](docs/privacy.md) has the details.
- It does not record what password managers mark as private. You can add apps it should ignore,
  except on Linux with Wayland, and you can pause it.
- Text that looks like a password, a key or a card number is hidden in lists and erased a day after
  you last used it. If you prefer, Copyard does not keep such text at all.
- Releases are built by a public workflow in this repository. Each file has a checksum and an
  attestation, which is proof of where it was built.
  [docs/releasing.md](docs/releasing.md#check-a-download) shows how to check it.

## What Copyard does not protect you from

- **Someone who can read your files.** Clips are stored without encryption. Other programs that run
  under your account can read them, and so can an administrator or anyone who gets hold of your
  disk. The disk encryption of your system helps against a lost or stolen computer.
- **Other programs that read the clipboard.** Most systems allow that, and Copyard cannot stop them.
- **A password it does not recognize.** Password managers have to mark their copies, and not all do.
  Apart from the mark there are only rules that guess, and they prefer missing a password over
  hiding ordinary text.
- **A changed download.** Releases are not signed yet, so your system cannot tell you who made them.
  Only download Copyard from its
  [release page](https://github.com/umutkocak/copyard/releases).
