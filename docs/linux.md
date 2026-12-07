# Linux and Steam Deck (early)

[Back to the README](../README.md)

> **Early and not ready for everyone.** The native Linux build is on
> [Bleeding Edge](https://github.com/Hailey-Ross/nativeMons/releases/tag/bleeding-edge) only, and nobody has played
> a game on it on a real Linux PC or Steam Deck yet. Keep backups of your saves.

## Getting it

Download **Download Linux ZIP** from [Bleeding Edge](https://github.com/Hailey-Ross/nativeMons/releases/tag/bleeding-edge).
It needs an x86-64 PC with Ubuntu 24.04, SteamOS 3.5 or a newer system. No Proton or Wine is needed for the
launcher.

1. Unzip it into a folder in your home folder, such as `~/Applications/nativeMons`.
2. Run `./NativeMonsLauncher` in that folder.

A stable Linux download comes with a later stable release. The Linux build updates itself from Bleeding Edge, like
the Windows one.

## What's in it

- **Engines:** Gen1Recomp, Fulldex, nativeplat, the Platinum PC port, the GBA player and 3DSrecomp+Zakuro are all
  native Linux builds in the zip.
- **3DS emulators:** Azahar and AzaharPlus install from the launcher as Linux builds. Until an update now being
  built arrives, they need JACK (`pipewire-jack` or `jack2`) installed to start.
- **Infinite Fusion:** it's a Windows game. It starts through Wine when `wine` is installed, and its saves are in
  Wine's folder (`WINEPREFIX`, or `~/.wine`).
- **Wide layout:** on short landscape screens, such as the Deck's 1280x800, the launcher opens with the menu in a
  column on the left and the chosen option shown large beside it.

## What has been tried

- On GitHub's build machines and an Arch Linux install: every program finds its libraries, the launcher draws its
  screens and runs, update checks, mods, Pokédex and wallpaper downloads work, Zakuro and nativeplat start, and the
  3DS emulators install and remove.
- **Not tried yet:** playing a game, a real Steam Deck and Game Mode, controllers, Discord status, and the Steam
  button.

## Reporting problems

Say it's Linux or a Steam Deck, with your distribution and its version.
[**New issue**](https://github.com/Hailey-Ross/nativeMons/issues/new)
