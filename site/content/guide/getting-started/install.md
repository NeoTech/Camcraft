+++
title = "Install"
description = "Download a release for your system, or build from source."
weight = 1
aliases = ["guide/install/"]
+++

## Which file do I download?

Download the [latest release](https://github.com/NeoTech/Camcraft/releases/latest)
for your computer. **You do not need a GitHub account to download.** Ignore the
`Source code` archives at the bottom of the release page.

## Windows

1. Download `camcraft-<version>-win-x64-setup.exe`.
2. Double-click the downloaded file. If Windows SmartScreen warns about an
   unrecognized app, click **More info → Run anyway** (pre-1.0 builds are not
   yet signed).
3. Follow the installer (installs for the current user, no administrator prompt)
   and launch **CamCraft** from the Start menu.

If the app closes at startup, the display freezes, or you need to report a
problem, see [Windows troubleshooting](@/guide/reference/windows-troubleshooting.md).

## macOS

1. Download `camcraft-<version>-macos-arm64.dmg` (for Apple Silicon Macs).
2. Open the `.dmg` file and drag `CamCraft.app` to **Applications**.
3. Open **CamCraft** from Applications. If macOS Gatekeeper blocks an ad hoc
   release, first try to open the app, then go to **System Settings → Privacy &
   Security** and choose **Open Anyway**. See
   [Apple's first-launch instructions](https://support.apple.com/en-us/102445).

## Linux

1. Download the `.AppImage` file (or `.deb` on Ubuntu/Debian).
2. For **AppImage:** run `chmod +x ./camcraft-*.AppImage` and start it directly
   (nothing is installed). For **`.deb`:** install the package and launch
   **CamCraft** from your application menu (or run `camcraft`).

## Other formats

- **Windows portable zip:** unzip it anywhere and run `camcraft-ui.exe`.
- **macOS portable zip:** `camcraft-<version>-macos-arm64.zip` holds
  `CamCraft.app`. The app runs from `CamCraft.app/Contents/MacOS/camcraft-ui`
  (`camcraft-cli` and `post` sit in the same `MacOS` folder).
- **Linux RPM:** install the `.rpm` package and start **CamCraft** from the
  application menu, or run `camcraft`.
- **Linux TAR.GZ:** extract it and run `./camcraft-ui` from the extracted folder.
- **Snap:** `sudo snap install --dangerous ./camcraft-*.snap`, then run
  `camcraft`.
- **Flatpak:** `flatpak install --user ./camcraft-*.flatpak`, then
  `flatpak run io.github.NeoTech.Camcraft`. The Freedesktop runtime is
  downloaded separately the first time.
- **Arch Linux:** install the `pkg.tar.zst` from the release, or build the
  recipe in the repository's `aur/` folder with `makepkg -si`.

### What is in the archives

The portable archives carry the desktop app (`camcraft-ui`), the
command-line tool (`camcraft-cli`), the standalone post processor (`post`),
and the assets the app needs: post processors, machine definitions, icons,
fonts and themes.

## Build from source

You need Rust 1.95 or newer.

```sh
cargo run   --release -p camcraft-ui                       # build and start the app
cargo build --release -p camcraft-app --bin camcraft-cli   # headless command line
cargo build --release -p camcraft-post --bin post          # standalone post processor
```

The command line is described, with runnable examples, in
[Command line](@/guide/automate/cli.md).

Next: [Your first part](@/guide/getting-started/first-run.md).
