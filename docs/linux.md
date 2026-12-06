# Linux and Steam Deck (early)

[Back to the README](../README.md)

> **Early and not ready for everyone.** This page is mostly about running the Windows download under Proton or
> Wine; a [native Linux build](#the-native-linux-build-bleeding-edge-untested) is on Bleeding Edge. Under Proton
> or Wine, only part of it has been tried, on a desktop stand-in rather than a real Deck.
> Expect rough edges, and keep backups of your saves. If you're not comfortable with a terminal, wait for a later
> release.

## What works so far

- The launcher starts under Proton (through umu-launcher) or Wine, with smooth drawing.
- Menus, adding a ROM folder, finding your games, title screens and wallpapers.
- Gen1Recomp games start from the launcher: Red started fullscreen at 1280x800 under GE-Proton.
- On short landscape screens, such as the Deck's 1280x800, the launcher opens in its **wide layout** on its own:
  the menu in a column on the left and the chosen option shown large beside it.

## Not tried or not working yet

- A real Steam Deck, and Game Mode.
- Fulldex, nativeplat, the Platinum PC port and the GBA player under Wine.
- 3DSrecomp+Zakuro: building a 3DS game under Wine.
- The file and folder pickers, which need a mouse and keyboard.
- Discord status, and "Open folder" buttons.
- The Steam button doesn't reach the launcher, so the guide overlay needs the keyboard or another button.

## Starting it

You need **umu-launcher** (recommended, it runs Proton) or **Wine**, plus `curl` (or `wget`) and `cabextract` (or
7-Zip).

1. Download the Windows zip and unzip it into a folder in your home folder, such as `~/Applications/nativeMons`.
2. In a terminal in that folder, run `chmod +x nativemons.sh`, then `./nativemons.sh`.

The first start sets up a Windows prefix in `~/.local/share/nativeMons/prefix`, which takes a minute.

**Settings, if you need them:**
- `WINEPREFIX`: use another prefix.
- `NATIVEMONS_RUNNER=wine` or `NATIVEMONS_RUNNER=umu`: choose the runner yourself.
- `PROTONPATH`: choose the Proton version that umu-launcher uses.

> **Since 0.0.9** the Windows download carries the Rust launcher. Everything on this page was tried with the
> earlier C# launcher; the Rust launcher hasn't been tried under Proton or Wine yet.

## Microsoft's GDI+

The earlier C# launcher needed this; the Rust launcher draws on its own and doesn't use GDI+.
Wine's own GDI+ drew the C# launcher with rough edges, and crashed under Proton 10. So on the first start,
`nativemons.sh` fetches Microsoft's GDI+ security update **KB3045171** (4.2 MB) from Microsoft's own update server.

- It checks the download's checksum, unpacks only `gdiplus.dll` without running anything, and checks that file too.
- It puts the file in the prefix and starts the launcher with it.
- The file is never part of the nativeMons download. Each player gets it from Microsoft.
- Each start checks it again, because a Proton update can replace it.

To skip it, start with `NATIVEMONS_NO_GDIPLUS=1`. The launcher still works, with rougher drawing.

## As a non-Steam game

To start it from Steam, add `NativeMonsLauncher.exe` as a non-Steam game, force a Proton version in its
compatibility settings, and start it once so Steam makes its prefix. Then:

1. Find the game's prefix in `~/.steam/steam/steamapps/compatdata/<id>/pfx`.
2. Run `./nativemons.sh --setup-prefix <that pfx folder>`.
3. Set the game's launch options to `WINEDLLOVERRIDES="gdiplus=n,b" %command%`.

## The native Linux build (bleeding edge, untested)

[Bleeding Edge](https://github.com/Hailey-Ross/nativeMons/releases/tag/bleeding-edge) has a Linux zip of its own:
**Download Linux ZIP**. It needs an x86-64 PC with Ubuntu 24.04, SteamOS 3.5 or a newer system. It has no Proton,
Wine or Microsoft GDI+ step for the launcher.

1. Unzip it into a folder in your home folder, such as `~/Applications/nativeMons`.
2. Run `./NativeMonsLauncher` in that folder.

- **Engines:** Gen1Recomp, Fulldex, nativeplat, the Platinum PC port and 3DSrecomp+Zakuro are all native Linux
  builds in this zip.
- **3DS emulators:** Azahar and AzaharPlus install from the launcher as Linux builds.
- **Infinite Fusion:** it's a Windows game. It starts through Wine when `wine` is installed, and its saves are in
  Wine's folder (`WINEPREFIX`, or `~/.wine`).
- **Updates:** the Linux build updates itself from Bleeding Edge, like the Windows one. A stable Linux download
  comes with a later stable release.

So far it has only been checked on GitHub's build machines: the launcher starts, draws its main screen and
installs an emulator there. Nobody has played a game on it on a real Linux PC or Steam Deck yet, so keep backups
of your saves.

## Reporting problems

Say it's Linux or a Steam Deck, with your distribution, and Proton or Wine with its version.
[**New issue**](https://github.com/Hailey-Ross/nativeMons/issues/new)
