# Linux and Steam Deck (early)

[Back to the README](../README.md)

> **Early and not ready for everyone.** Games start and run on it, but nobody has played one through on a real
> Linux PC or Steam Deck yet. Keep backups of your saves.

## Getting it

Click **Download Linux ZIP** on [Stable](https://github.com/Hailey-Ross/nativeMons/releases/tag/stable), or on
[Bleeding Edge](https://github.com/Hailey-Ross/nativeMons/releases/tag/bleeding-edge) for the newest changes.
It needs an x86-64 PC with Ubuntu 24.04, SteamOS 3.5 or a newer system. No Proton or Wine is needed for the
launcher.

1. Unzip it into a folder in your home folder, such as `~/Applications/nativeMons`.
2. Run `./NativeMonsLauncher` in that folder.

The Linux build updates itself from the channel chosen on the Updates page (Stable or Dev), like the Windows one.

## Steam Deck

The same releases also have **nativeMons-linux-x64.AppImage**, the Linux package as one file, which suits the Deck.

### Installing the AppImage

1. In Desktop Mode, download `nativeMons-linux-x64.AppImage` from the release's assets
   ([Stable](https://github.com/Hailey-Ross/nativeMons/releases/tag/stable) or
   [Bleeding Edge](https://github.com/Hailey-Ross/nativeMons/releases/tag/bleeding-edge)).
2. Move it to a folder of your own, such as `~/Applications`.
3. Make it runnable: right-click it in Dolphin, **Properties**, **Permissions**, tick **Is executable**. Or in Konsole:
   `chmod +x ~/Applications/nativeMons-linux-x64.AppImage`.
4. Double-click it to start the launcher.

### Where things are kept

An AppImage can't be written to, so on its first start it copies the launcher to
`~/.local/share/nativeMons` (or `$XDG_DATA_HOME/nativeMons`) and runs it from there. That copy holds everything the
launcher writes: its settings and backups in `state`, the engines' saves in their folders, and installed 3DS
emulators and PC games. A newer AppImage refreshes the copy's program files on its first start and leaves those
alone. Back up that folder to keep your saves.

The launcher's own updates (the Updates page) update the copy; the AppImage file stays as it was, and starting the
same AppImage again doesn't undo the update.

Unpacked into a folder you can write to (`--appimage-extract`, or by RecompLauncher), it copies nothing and keeps
everything in that folder instead.

### Adding it to Steam

To start it from Game Mode, add it to Steam as a non-Steam game:

1. In Desktop Mode, open Steam and choose **Games**, **Add a Non-Steam Game to My Library**.
2. Click **Browse**, set the file type to **All Files**, pick `nativeMons-linux-x64.AppImage`, and click
   **Add Selected Programs**.
3. Optional: in the game's **Properties**, rename it to `nativeMons`. For library art, the launcher's logo is
   [`assets/logo.png`](../assets/logo.png) in this repository.
4. Back in Game Mode, it is under **Non-Steam** in the library.

Don't set a compatibility tool (Proton) for it: it is a native Linux program.

Typing, such as naming a save, always uses the launcher's own keyboard on a Steam Deck, and choosing files and folders
always uses its own file browser, where memory cards and USB drives are listed too.

## What's in it

- **Engines:** Gen1Recomp, Fulldex, nativeplat, eidos, the GBA player and 3DSrecomp+Zakuro are all
  native Linux builds, in the zip and the AppImage.
- **3DS emulators:** Azahar and AzaharPlus install from the launcher as Linux builds.
- **Infinite Fusion:** it's a Windows game. It starts through Wine when `wine` is installed, and its saves are in
  Wine's folder (`WINEPREFIX`, or `~/.wine`).
- **Game windows:** games open as X11 windows (through XWayland on a Wayland desktop, as in Game Mode), so the guide
  button's menu and the Pokédex (F3) can open over them.
- **Wide layout:** on short landscape screens, such as the Deck's 1280x800, the launcher opens with the menu in a
  column on the left and the chosen option shown large beside it.

## What has been tried

- On GitHub's build machines and an Arch Linux install: every program finds its libraries, the launcher draws its
  screens and runs, update checks, mods, Pokédex and wallpaper downloads work, Zakuro and nativeplat start, and the
  3DS emulators install and remove. On GitHub's build machines, the AppImage also copies itself out and starts the
  launcher.
- In a desktop window (Arch Linux under WSLg): the menu runs and powers off cleanly, and Red on Gen1Recomp, FireRed
  on the GBA player and Platinum on Fulldex start, run until closed, and have their saves checked after.
- **Not tried yet:** playing a game through, a real Steam Deck and Game Mode, controllers, Discord status, and the Steam
  button.

## Reporting problems

Say it's Linux or a Steam Deck, with your distribution and its version.
[**New issue**](https://github.com/Hailey-Ross/nativeMons/issues/new)
