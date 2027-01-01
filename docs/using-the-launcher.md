# Using the launcher

[Back to the README](../README.md)

Getting around the menus, adding games by dropping files on the window, what you can do while a game runs, shortcuts,
and what happens the first time you start it.

## Getting around

The launcher looks like a phone-sized Pokédex in the colors of the game you're on, and unfolds into a tablet for
**Move**. The home screen shows the game you played last: its intro plays in the **Play** tile, and one of its towns
is the wallpaper, both captured from your own ROM on your PC. Below are **Games**, **Collection**, **Mods**,
**ROMs**, **Emu** (the 3DS emulators), **Move**, **Settings** and **Exit**. With **Companion** on in Settings, a card
on the home screen shows your companion growing.

| Control | Move | Select | Back |
|---|---|---|---|
| Controller | D-pad or left stick | A | B |
| Keyboard | Arrow keys or WASD | Enter | Esc |
| Mouse | Hover | Click | Right-click |

**Typing with a controller:** when you need to type something, such as a save's name, a keyboard opens in the launcher
if you last used a controller. X deletes, Y adds a space, LB and RB move in the text, and Menu is OK (the page shows
your own controller's names). After a mouse or a real keyboard, you get an ordinary text box instead.

**Choosing a file or folder with a controller** opens the launcher's own file browser. Back goes up a folder, and out of
the first page it cancels. For a folder, open it and choose **Use this folder**.

With the mouse, you can also click the device's own D-pad and buttons, and drag its shell to move the window.

A few things to look out for:
- The highlighted app's icon moves (the Games Poké Ball shakes as if mid-catch), and opening an app grows its icon to
  fill the screen.
- A spinning rainbow Poké Ball means the launcher is working on something: starting up, preparing a game, backing up
  a save, making a title screen, or fetching Pokémon pictures and Pokédex entries.
- Closing the launcher powers it down like an old device: the screen shrinks to a dot, the lights go out, and it
  drops off the bottom of the screen.

A game's page in **Games** has **Play**, its engine and ROM version, **Randomize**, **Saves**, **Nuzlocke**, **Game
options**, **Controller buttons**, mods, **Save backups** and **Export save**, and **Open in PKHeX** and **Open in
OpenHome**. See [Nuzlocke and randomized runs](runs.md).

## While you play

- **The guide button** (Xbox, or the PS button) opens a menu over the game: resume, the Pokédex, settings, that game's
  controls, or close the game (see [Settings](settings.md#controls-and-screenshots)). DS games on Fulldex open
  Fulldex's own menu instead.
- **F3**, or both stick clicks (L3 + R3), opens the Pokédex for that game straight away, when
  [Pokédex while you play](settings.md#pokédex-while-you-play) is on.

## Adding games by dropping files

Drop files on the window from any menu screen:
- **A folder** becomes one of your ROM folders. Zips inside it aren't opened: drop those on their own.
- **A ROM** (`.gb`, `.gbc`, `.gba`, `.nds`, `.3ds`, `.cci`) is used where it is, without the rest of its folder.
- **A `.zip`**: its ROMs are copied into `state\roms`, and the zip itself isn't changed. Unzip
  3DS games yourself: they're too big to copy.
- **A `.sav`** goes to **Import saves**.

Afterward, a page says which game each ROM turned out to be. If a ROM isn't one nativeMons runs, the page says so
and shows its SHA-1. **ROMs > Add a ROM file** does the same from a file picker. ROMs added on their own, and copies
taken from a zip, are listed on the **ROMs** page, where you can remove them.

## Shortcuts

`NativeMonsLauncher.exe --game <id>` starts a game straight away, and closes the launcher when the game ends. The id
is the game's name in lowercase, such as `firered`, `crystal` or `black2`.
- `--slot <number or name>` picks which of the game's saves to use.
- `--launcher` opens the menu on that game's page instead of starting it.
- If the launcher is already open, it takes the request itself.
- `--play <id>` still works too.

## The first start

The first start after adding ROMs takes about a minute behind the splash screen:
- Your Game Boy and GBA games are prepared for Gen1Recomp from your ROMs, three at a time.
- The game the menu opens on gets its title screen and town wallpaper. The other games get theirs in the background
  once the menu is up.

All of this runs out of sight at low priority. Most of the load is Windows Defender scanning the many small files
this writes. After that, the launcher opens in about a second.
