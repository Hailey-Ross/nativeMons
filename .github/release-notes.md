## Setup

**What you need:** a Windows 10 or 11 PC, and your own Pokémon game files (ROMs). No games come with nativeMons. On Linux or a Steam Deck (early), download the Linux ZIP instead and follow [the Linux guide](https://github.com/Hailey-Ross/nativeMons/blob/main/docs/linux.md). On a Steam Deck you can also use **nativeMons-linux-x64.AppImage** from the Assets below; see [the Steam Deck guide](https://github.com/Hailey-Ross/nativeMons/blob/main/docs/linux.md#steam-deck).

1. **Download** the zip: click **Download Windows ZIP** above.
2. **Unzip it.** Right-click the downloaded file and choose **Extract All...**, then **Extract**. Put the folder somewhere easy to find, such as your Documents or Desktop (not inside Program Files).
3. **Open it.** In the new folder, double-click **NativeMonsLauncher**.
   - If Windows shows **"Windows protected your PC"**, click **More info**, then **Run anyway**. This appears because nativeMons is a free project without a paid signing certificate.
4. **Add your games.** The first time, nativeMons walks you through a short setup: choose **Add a folder** and pick the folder your game files are in. Or just drag that folder onto the nativeMons window. Later, more folders go in under **ROMs**.
   - It finds Game Boy, Game Boy Color, Game Boy Advance and DS games (`.gb`, `.gbc`, `.gba`, `.nds`) and 3DS games (`.3ds`, `.cci`). The file names don't matter. A `.zip` in the folder isn't opened: drag it onto the window instead.
5. **Wait about a minute the first time.** nativeMons gets your games ready behind its loading screen. After that it opens in about a second.
6. **Play.** Choose **Games**, pick a game, and press **Play**.

**Prefer winget?** `winget install HaileyRoss.nativeMons` in Terminal, where a new version can take a while to arrive. From 0.1.0e, your saves stay in a folder winget doesn't delete. If winget gave you 0.1.0c, copy its folder somewhere else before you upgrade or uninstall. See [Install with winget](https://github.com/Hailey-Ross/nativeMons/blob/main/README.md#install-with-winget).

**Already have saves from another emulator?** Choose **Settings**, then **Import saves**. Your original save files aren't changed.

**A DS game that won't start?** Some DS ROMs need a small fix first. nativeMons offers it when it finds one, and the fix is built in.

## Games

| Engine | Games |
|---|---|
| **Gen1Recomp** (native, with mods) | Red, Blue, Yellow, Gold, Silver, Crystal, Ruby, Sapphire, FireRed, LeafGreen, Emerald |
| **Fulldex** (widescreen, 60 fps) | FireRed, LeafGreen, Emerald, HeartGold, SoulSilver, Platinum, Black, White, Black 2, White 2 |
| **nativeplat** (native) | Diamond, Pearl, Platinum, HeartGold, SoulSilver, Ruby, Sapphire, Emerald (optional for all but Diamond and Pearl) |
| **eidos** (native, experimental) | Black, White (optional; from a clean English dump) |
| **3DSrecomp+Zakuro** (native, recommended over the emulators) | X, Y, Omega Ruby, Alpha Sapphire, Sun, Moon, Ultra Sun, Ultra Moon: each game's code is recompiled once on your PC from your own decrypted dump (about 10 to 20 minutes per game). No game code is in the download. |
| **A 3DS emulator you choose** (optional fallback) | X, Y, Omega Ruby, Alpha Sapphire, Sun, Moon, Ultra Sun, Ultra Moon, for encrypted dumps or if you prefer one: turn on 3DS games under **Emu**, then install AzaharPlus there (recommended; Azahar is the backup). Needs `.3ds` dumps of your own cartridges: encrypted ones play with AzaharPlus. |

Where several engines have a game, it starts in Fulldex if Fulldex has it, otherwise in Gen1Recomp (Ruby, Sapphire). Switch on that game's page. The engines share one save, if your ROM works with them.

## Controls

- **D-pad or left stick:** move. **A:** select. **B:** back.
- **Keyboard:** arrow keys or WASD, Enter, Esc.
- **Typing and choosing files with a controller:** a keyboard and a file browser open in the launcher itself, always on a Steam Deck.
- **Mouse:** hover to select, click to choose, right-click to go back. The D-pad and buttons on the device can be clicked too, and dragging its shell moves the window.
- **The guide button** (Xbox, or the PS button) opens an overlay while a game runs: resume, the Pokédex (when it's on), a few settings, that game's controls, or close it. **F3** or **L3 + R3** opens the Pokédex directly.
- **In a game:** **Settings > Controls** lists each engine's keys, such as saving, fast forward, snapshots and screenshots. **Settings > Screenshots** opens the folders they're saved in. **Settings > Button layout** sets Nintendo, Xbox or swapped A and B buttons, and a game's **Controller buttons** page changes single buttons.

## What's in it

- **One launcher** for every game, shaped like a phone-sized Pokédex that takes on each version's colors, with a phone-style screen. A game's intro plays in its Play button, and its home screen shows one of its towns as the wallpaper, both captured from your own ROM on your PC.
- **Game options for every game:** volume, music, sound effects, fullscreen, widescreen, smooth scaling, text speed, battle scene, battle style and sound, set once in Settings or per game. Each is left alone until you choose. Options kept in the save cover every game from Red to Black 2 and White 2, not the 3DS games yet.
- **Several saves per game**, each with a name you choose. Switch, copy, rename or delete them from a game's page, and import saves with their trainer, play time, badges and party shown first.
- **My Collection:** a Pokédex from 001 to 1025, with National and regional lists (Kanto to Paldea) and full entries for what you've caught, with types, base stats and abilities as the game's generation had them, including the games you have it in and any shinies. Entries come from PokéAPI. It counts each Pokémon once across all your saves, against the entries your games cover. Pokémon in a party, a box or the Day Care count as caught. ROM hacks and fan games never count toward it; they have a section of their own, where Infinite Fusion's Pokédex is read from its saves, fusions included.
- **Move Pokémon** as boxes, like Pokémon HOME: the Pokédex unfolds into a tablet with two games' boxes side by side, drag a Pokémon from one to an empty slot in the other, or with a controller press A to pick it up (the cursor jumps to the other game), X to switch games and LB/RB to change boxes. If a moved Pokémon isn't legal in its new game, the message says what was found. Between games, using PKHeX.Core, with both saves backed up first. If attacks or a held item stand in the way, you choose what to delete or change, then retry. A Pokémon copied by hand keeps its original data, which comes back when it returns to its own generation. A preview shows what changes before it moves, both saves are read back afterward, and moves between Japanese and international Game Boy saves are refused.
- **One save across engines** on Ruby, Sapphire, FireRed, LeafGreen, Emerald, HeartGold, SoulSilver, Platinum, Black and White, with every conversion checked before it's used. Sharing with Gen1Recomp waits while a Nuzlocke or randomized run is in progress.
- **Portable:** saves, settings and mods stay in the launcher's folder, for every engine (an existing Infinite Fusion installation keeps its own). Gen1Recomp's saves come over from `%APPDATA%\LOVE\nativemons` on the first start, every file checked; that takes a few minutes once, and the old folder is left as a backup.
- **Save backups:** checked copies before anything changes, a corruption check after each game, and restore from a game's page.
- **Import and export saves:** plain `.sav` files for emulators and flash carts, and Checkpoint folders for the 3DS.
- **Open in PKHeX or OpenHome:** a game's page opens your own copy of either, ready for that game's save.
- **Settings** for every engine in one place, including **Download Pokedex** for offline play.
- **Updates:** the launcher checks this project's releases, shows a short banner when a build is ready, and can update itself and every engine from one checked download, leaving your saves and settings alone. Choose **Stable** or **Dev** on the Updates page. Stable releases have a version number, raised for notable changes; [CHANGELOG.md](https://github.com/Hailey-Ross/nativeMons/blob/main/CHANGELOG.md) lists them.
- **Several copies of a game:** if your folders hold more than one version, a game's page lets you choose which to use. ROM hacks are games of their own, named after their file (rename them on their page), on Fulldex with their own saves.
- **Pokémon Infinite Fusion:** from Games, import it into the launcher (from your own copy, its zip or its GitHub), which then keeps the game and its saves in its own folders and updates it; your existing saves are copied in. Or add your existing installation, which runs where it is with its saves where the game keeps them. Saves are backed up before each session either way.
- **Add a PC game:** any other self-contained game with its own program can be added from Games: point to its folder (run where it is), give its `.zip` (unpacked into the launcher), or choose its `.exe`. No extras: the launcher starts it and leaves its saves to the game.
- **Quick start:** games open straight at their title screen. On Gen1Recomp, and nativeplat's Diamond, Pearl and Platinum, the last game you played waits there while the menu is open, so Play starts it at once; DS games on Fulldex and 3DS games on 3DSrecomp+Zakuro start from a title-screen snapshot, used only while your save is exactly the one it was made from. Turn it off in Settings.
- **Discord status:** while you play, Discord shows "Playing nativeMons" with the game, a play timer and a button to nativeMons on GitHub. It clears when the game closes. Turn it off in Settings.
- **Drop files on the window:** ROM folders, single ROMs, `.zip` files of ROMs (copied out, the zip unchanged) and `.sav` saves. A page says what each ROM turned out to be.
- **Shortcuts:** `NativeMonsLauncher.exe --game <id> [--slot <save>] [--launcher]` starts a game, optionally on a chosen save, or opens its page. If the launcher is already open, it takes the request.
- **Mods** for Gen1Recomp games, from a `.zip` or straight from the Gen1Recomp community mod index (**Find mods**), with the mods they need installed from where you choose and the ones they clash with pointed out, and **hails.nds-Patcher** for `.nds` ROMs that won't load, built into the launcher. When mods clash, a red banner says so until you settle it.
- **ROM hacks known by their hash:** Rocket Edition, BugLime, Unbound, Adventure Red Chapter, FireRed Evolved, Emerald Imperium, Elite Redux, True Black and more get their proper name whatever their file is called. A GBA hack's title screen plays in its Play button, captured with mGBA; until then, and for its wallpaper, it shows its base game's.
- **Our own GBA player:** GBA games and hacks now play in `engines\gbawide`, built from our Fulldex fork: FireRed, LeafGreen and Emerald in widescreen (the window's shape, or a ratio you choose), hacks at 3:2, with a pause menu (Esc, Guide, or Start and Select) for widescreen, scaling, volume, FPS and fast forward, and RetroAchievements with the account you log in to in Fulldex. Romhacks and versions our patches don't cover (Ruby, Sapphire, other languages, Unbound, Radical Red, Rocket Edition, BugLime, Adventure Red, FireRed Evolved, Elite Redux and more) are widened by PokeDaisy's EXPAND. Based on PokeDaisy by Lidor Itzhari - https://github.com/lidor30/pokedaisy. Ultra Violet plays too, from its `.gba` or its `.ips` (with your FireRed 1.0), saved as `ultraviolet.sav` as in Fulldex. Saves stay where Fulldex keeps them. DS games still play in Fulldex.
- **Rebuilt in Rust:** the launcher is now a Rust program, with the same look, folders, saves and settings. Pages change more smoothly, and a **Light mode** for low-end PCs and handhelds runs animations at 30 frames a second (on by itself where it helps, with a switch in Settings).
- **Wide layout** for landscape screens, with the chosen option shown large beside the menu. It turns on by itself on short screens such as a Steam Deck's, and has a switch in Settings.
- **Linux and Steam Deck (early, not ready for everyone):** a native Linux build, without Proton or Wine: click **Download Linux ZIP** above, or on a Steam Deck use the AppImage from the Assets. See [the Linux guide](https://github.com/Hailey-Ross/nativeMons/blob/main/docs/linux.md).
- **Games** lists the original games, then ROM hacks and fan games, each section folding away with A, or Left and Right.
- **New icons** on the home screen and through the menus, drawn in the games' own style. The highlighted one moves, a highlighted Play waves hello now and then, opening an app grows its icon to fill the screen, and closing powers the launcher down like an old device before it drops away.
- **Nuzlocke runs:** from a game's page, Classic or Hardcore rules (or your own), tracked as you play, with advice or, if you choose, blocking.
- **Randomized runs:** randomize wild Pokémon, trainers, types, abilities and evolutions from a seed, on a copy beside your normal game: 3DS games, DS games except Diamond and Pearl, GBA games and Game Boy games. Randomized 3DS dumps in your ROM folders become games of their own.
- **Pokédex while you play:** F3, or L3 + R3 on a controller, opens the running game's Pokédex over it (on in Settings). Hints for Pokémon you haven't met are off to start.
- **Button layouts:** Nintendo, Xbox or swapped A and B for every game whose buttons can be changed, and single buttons per game.
- **Streamer overlay:** files for OBS with your party and run, in several layouts and themes.
- **Companion:** an optional egg on the home screen that hatches and grows as you play.

## Testing and reports

- One problem per report if you can, with the game, what you did and what you expected. A screenshot helps a lot.
- **Back up your saves** before moving Pokémon or restoring to a device.
- If the launcher closes on a problem, it asks at the next start whether to send the crash log (**Settings > Send crash logs**).
- Report here: [**New issue**](https://github.com/Hailey-Ross/nativeMons/issues/new). Don't attach ROMs.

**Please test:** a controller through every screen, moving Pokémon between your own saves, and restoring an exported save on a real 3DS.

## Known issues

- **Shared saves:** a save with Gen1Recomp mod content may not pass the conversion check, in which case the two stay separate and the launcher tells you. Quicksaves and save states aren't shared, only in-game saves. Not yet played back and forth by hand.
- **Cross-generation moves:** moves with no real transfer between the games, such as Gen 5 to Gen 3 or anything into a Game Boy game, use OpenHome's converter. Form, ball and origin may change, and PKHeX may flag the result as not legal. Try one in battle before relying on it.
- **nativeplat:** experimental, from its own project; HeartGold, SoulSilver, Ruby, Sapphire and Emerald are new on it since 0.0.9c. Ruby and Sapphire need the original release (Rev 0) or Rev 2; Rev 2 is new in 0.0.9e. Keep a backup.
- **Intros and town wallpapers:** intros need a game prepared or a ROM the engine accepts. Town wallpapers cover the Game Boy, Game Boy Color and GBA games with a ROM Gen1Recomp accepts, Diamond, Pearl and Platinum with one nativeplat accepts, and HeartGold, SoulSilver, Black, White, Black 2 and White 2 once decrypted. Black, White, Black 2 and White 2 use a shot from the game's opening, closer in than the others. They're captured in the background the first time, which takes a few minutes per game.
- **Linux and Steam Deck:** early. The native Linux build has been tried on GitHub's build machines and an Arch Linux install, where games start and run, but not on a real Steam Deck, and no game has been played through on it yet. See [the Linux guide](https://github.com/Hailey-Ross/nativeMons/blob/main/docs/linux.md).
- **3DS export:** only part of this has been tried on a real 3DS. Game Boy saves from another emulator can't be exported for Virtual Console, because they carry that emulator's clock.
- **Gen1Recomp launcher features** with no replacement yet: carts, box tools, skins and mod asset-pack import. Online play is removed.
- **My Collection** counts National Dex entries, so the total is the largest Pokédex among your games.

## Credits

Parts of Gen1Recomp inspired this project and helped with research along the way. For the Gen1Recomp engine included here: Based on the Pokemon Gen 1 Recompilation Project by BOIS CLUB GAMES, LLC (https://github.com/bryanthaboi/gen1recomp).

The GBA player follows Pokemon GBA Widescreen by mamesj and uses [mGBA](https://mgba.io) by endrift and contributors. [Pokémon Fulldex](https://github.com/mamesj/fulldex) by mamesj, a fork of [ssrecomp](https://github.com/ClickingMaster/ssrecomp), using [melonDS](https://melonds.kuribo64.net) and [mGBA](https://mgba.io). [nativeplat](https://github.com/sohamb117/gen4recomp) by sohamb117; not affiliated with nativeMons. [eidos](https://github.com/Project-Holon/eidos) by Oukil Ilias and Project Holon (MIT, carrying Mozilla's root certificates under MPL-2.0), from the [aletheia](https://github.com/Project-Holon/aletheia) decompilation; not affiliated with nativeMons. [Zakuro](https://github.com/fearkov/zakuro) and [3dsrecomp](https://github.com/fearkov/3dsrecomp) by fearkov, with [Zig](https://ziglang.org); not affiliated with nativeMons. [PKHeX](https://github.com/kwsch/PKHeX) by Kaphotics and contributors. Pokédex entries from [PokéAPI](https://pokeapi.co). [OpenHome](https://github.com/andrewbenington/OpenHome) by Andrew Benington. Sprites served by [hailsDotGO](https://pogo.hails.app). Launcher design from the Skate 3 Rust Engine's [hails-additions](https://github.com/Hailey-Ross/rusty-trucks/tree/hails-additions) branch.

Not affiliated with or endorsed by Nintendo, Creatures Inc., GAME FREAK inc. or The Pokémon Company.
