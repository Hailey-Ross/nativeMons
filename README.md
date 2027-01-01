<p align="center"><img src="assets/banner-title.png" alt="nativeMons" width="100%"></p>

[![Engine sync](https://img.shields.io/github/actions/workflow/status/Hailey-Ross/nativeMons/engine-sync.yml?label=Engine%20sync&style=for-the-badge)](https://github.com/Hailey-Ross/nativeMons/actions/workflows/engine-sync.yml)
[![Bleeding Edge](https://img.shields.io/github/actions/workflow/status/Hailey-Ross/nativeMons/bleeding-edge.yml?branch=dev&label=Bleeding%20Edge&style=for-the-badge)](https://github.com/Hailey-Ross/nativeMons/releases/tag/bleeding-edge)
[![Release](https://img.shields.io/github/actions/workflow/status/Hailey-Ross/nativeMons/release.yml?branch=main&label=Release&style=for-the-badge)](https://github.com/Hailey-Ross/nativeMons/releases/latest)
<a href="https://quiverlauncher.com/apps/nativemons"><img src="https://cdn.quiverlauncher.com/v1/badges/nativemons/status.svg" alt="Quiver Launcher status" height="28"></a>
[![winget](https://img.shields.io/winget/v/HaileyRoss.nativeMons?style=for-the-badge&label=winget)](#install-with-winget)

> [!NOTE]
> **The launcher is now written in Rust.** It came to everyone in 0.0.9 through the normal update: nothing to
> download or set up.
> [More about the Rust launcher](#the-rust-launcher).

**nativeMons** lets you play every Pokémon generation, from Red to Ultra Moon, as native PC games. Pick a game from
one menu with a controller, keyboard or mouse, and it starts on its own engine. It runs on Windows, with early support
for [Linux and the Steam Deck](docs/linux.md). On Windows, it's also [available in winget](#install-with-winget).

- **Native ports, not emulation.** Each game runs on a PC port of it. Most engines are forks that keep pulling their
  upstream updates; eidos is its project's own release.
- **3DS games too.** X to Ultra Moon run natively with 3DSrecomp+Zakuro, built once on your PC from your own
  cartridge dump. A 3DS emulator is there as an optional fallback.
- **Your saves, kept safe.** Each game's save is backed up before every session, checked after it, and shared by
  every engine that game can run on.
- **Your collection.** A Pokédex across all your games, one over the game while you play, and Pokémon moved
  between generations.
- **Challenge runs.** Track a Nuzlocke run, or randomize a game from a seed, each beside your normal saves.
- **Fan games and more.** It installs Pokémon Infinite Fusion for you, and runs any other PC game you add.

You need your own game files (ROMs): no games come with nativeMons. Not affiliated with or endorsed by Nintendo,
Creatures Inc., GAME FREAK inc. or The Pokémon Company.

<p align="center"><a href="https://assets.hails.cc/nativeMons/main-screen-preview.gif"><img src="assets/main-screen-preview.gif" alt="The nativeMons home screen: a Pokédex-style launcher showing Platinum's title screen in the Play tile over a town wallpaper, with Games, Collection, Mods, ROMs, Move, Settings and Exit. Select it for the full-size version." width="360"></a></p>

## Supported games

The first engine listed is the default; a game's page switches it to another.

### Generations 1 to 5

| Gen | Games | Engines |
|:-:|---|---|
| 1 | Red, Blue, Yellow | Gen1Recomp |
| 2 | Gold, Silver, Crystal | Gen1Recomp |
| 3 | Ruby, Sapphire | Gen1Recomp, nativeplat |
| 3 | FireRed, LeafGreen | Fulldex, Gen1Recomp |
| 3 | Emerald | Fulldex, Gen1Recomp, nativeplat |
| 4 | Diamond, Pearl | nativeplat |
| 4 | HeartGold, SoulSilver | Fulldex, nativeplat |
| 4 | Platinum | Fulldex, nativeplat |
| 5 | Black, White | Fulldex, eidos |
| 5 | Black 2, White 2 | Fulldex |

### Generations 6 and 7 (3DS)

| Gen | Games | Engines |
|:-:|---|---|
| 6 | X, Y, Omega Ruby, Alpha Sapphire | **3DSrecomp+Zakuro** (recommended), 3DS emulator |
| 7 | Sun, Moon, Ultra Sun, Ultra Moon | **3DSrecomp+Zakuro** (recommended), 3DS emulator |

- **3DS games:** [3DSrecomp+Zakuro](docs/3ds.md#3dsrecompzakuro) plays them more smoothly than an emulator. An
  [emulator](docs/3ds.md) (AzaharPlus or Azahar, installed from the launcher if you want one) is the fallback, and
  AzaharPlus is the only way to play an encrypted dump.
- **Fan games:** [Pokémon Infinite Fusion and Infinite Fusion 2](docs/pc-games.md#pokémon-infinite-fusion-and-infinite-fusion-2)
  need no ROM: the launcher installs them.
- **Your ROMs:** most engines expect the US release of a game, and the launcher tells you if a ROM isn't one it
  can run. [Games and ROMs](docs/games-and-roms.md) covers which dumps work, several versions of one game, and ROM
  hacks.

## Get started

**Which download?**
- **[Stable](https://github.com/Hailey-Ross/nativeMons/releases/tag/stable)** (recommended): checked before every
  release. [CHANGELOG.md](CHANGELOG.md) lists what each version changed.
- **[Dev](https://github.com/Hailey-Ross/nativeMons/releases/tag/bleeding-edge):** every new change as soon as it's
  made. It can break, so back up your saves.

**What you need:** Windows 10 or 11 (or, early, [Linux or a Steam Deck](docs/linux.md), or very early an
[Apple Silicon Mac](docs/macos.md)), and your own game files (ROMs).

1. **Download it.** On the release page, click **Download Windows ZIP**.
2. **Unzip it.** Right-click the file, choose **Extract All...**, then **Extract**. Keep the folder somewhere easy to
   find, such as Documents or the Desktop (not Program Files).
3. **Open it.** Double-click **NativeMonsLauncher** in that folder.
   - If Windows says **"Windows protected your PC"**, click **More info**, then **Run anyway**. nativeMons is free and
     has no paid signing certificate, so Windows doesn't know it yet.
4. **Add your games.** Choose **Add a folder** and pick the folder your ROMs are in, or drag that folder onto the
   window. You can add more later under **ROMs**.
   - It finds Game Boy, Game Boy Color, GBA and DS games (`.gb`, `.gbc`, `.gba`, `.nds`) and 3DS games (`.3ds`,
     `.cci`), in English except on 3DS. A zipped ROM in the folder isn't found: drag that `.zip` onto the window. File
     names don't matter: it reads each ROM to tell which game it is.
   - 3DS games set themselves up: the launcher asks once, then builds each one in the background while you use it.
5. **Give it a minute the first time** while it gets your games ready. After that it opens in about a second.
6. **Play.** Choose **Games**, pick a game, and press **Play**.

### Install with winget

nativeMons is in winget, the package manager that comes with Windows 11 and current Windows 10. In Terminal:

```
winget install HaileyRoss.nativeMons
```

Then open a new Terminal window, type `nativemons` to start it, and carry on from step 4 above. winget can be a release
behind the download on this page.

winget deletes a program's whole folder when it updates or uninstalls it. So from 0.1.0e, the launcher sets itself up in
`%LOCALAPPDATA%\Programs\nativeMons` the first time you start it. Your saves stay there, and it updates itself. To remove
nativeMons completely, uninstall it in winget and delete that folder too.

> [!WARNING]
> **If winget gave you 0.1.0c, don't run `winget upgrade` or `winget uninstall` on it yet:** they delete your saves with
> it. First copy the `nativeMons` folder out of `%LOCALAPPDATA%\Microsoft\WinGet\Packages\HaileyRoss.nativeMons_...`, and
> play from that copy. `winget upgrade --all` counts too.

**Saves from another emulator?** **Settings > Import saves** brings them in and leaves the originals as they are.

**A DS game that won't start?** Some DS ROMs need a small fix first (their secure area decrypted), and the launcher
offers it when it finds one. The fix is built into the launcher, so nothing else needs installing.
The first time, it downloads DeSmuME to read the key table the fix needs from it.

## Guides

| Guide | What's in it |
|---|---|
| [Using the launcher](docs/using-the-launcher.md) | Getting around, adding games by dropping files, shortcuts, the first start |
| [Games and ROMs](docs/games-and-roms.md) | Which dumps each engine takes, several versions of a game, ROM hacks |
| [3DS games](docs/3ds.md) | 3DSrecomp+Zakuro and the optional emulators |
| [PC games](docs/pc-games.md) | Pokémon Infinite Fusion and Infinite Fusion 2, and any other PC game |
| [Saves](docs/saves.md) | Save slots, import and export, one save across engines, backups |
| [Nuzlocke and randomized runs](docs/runs.md) | Nuzlocke rules, and randomized copies of your games |
| [My Collection and Move Pokemon](docs/pokemon.md) | Your Pokédex across games, and moving Pokémon between them |
| [Mods](docs/mods.md) | Gen1Recomp mods: installing, finding, and mods that need or clash with others |
| [Settings](docs/settings.md) | Game options, quick start, button layout, the Pokédex while you play, streamer overlay, companion, crash reports, updates |
| [Engines](docs/engines.md) | nativeplat, eidos, and everything nativeMons is built from |
| [Building from source](docs/building.md) | Building it yourself, the Rust launcher, and the pre-release check |
| [Linux and Steam Deck (early)](docs/linux.md) | Early, not ready for everyone: the native Linux build |
| [macOS (very early)](docs/macos.md) | Bleeding Edge only, untested on a real Mac: the Apple Silicon build |

## The Rust launcher

From version 0.0.9, the launcher is rebuilt in Rust (`launcher-rs/`), replacing the earlier one written in C#.
Every screen, game, save tool and update path was checked against the old launcher before the switch.

- **How it arrives:** through the normal update. It takes the old launcher's place, with the same folders, saves
  and settings, so there's nothing to download or set up.
- **It looks the same,** with a few improvements: smoother page changes, Move Pokémon opening from its icon, and
  the launcher opening in your last game's colors.
- **Lighter on low-end PCs:** a still menu redraws only what changes, and a **Light mode** (on by itself where it
  helps, with a switch in Settings) runs animations at 30 frames a second and pauses a 3DS game's background build
  while you play.
- **Linux and the Steam Deck:** a native Linux build, without Proton or Wine, from 0.0.9g (early), and an AppImage
  for the Steam Deck from 0.1.0.

[Building from source](docs/building.md#the-rust-launcher) covers building it, and
[notes/rust-launcher.md](notes/rust-launcher.md) how it works.

## Credits

Parts of Gen1Recomp inspired this project and helped with research along the way. For the Gen1Recomp engine included here: Based on the Pokemon Gen 1 Recompilation Project by BOIS CLUB GAMES, LLC (https://github.com/bryanthaboi/gen1recomp).

- [Pokémon Fulldex](https://github.com/mamesj/fulldex) by mamesj, a fork of [ssrecomp](https://github.com/ClickingMaster/ssrecomp) by ClickingMaster, using [melonDS](https://github.com/melonDS-emu/melonDS) and [mGBA](https://github.com/mgba-emu/mgba).
- [nativeplat](https://github.com/sohamb117/gen4recomp) by sohamb117, from the pret decompilations. Not affiliated with nativeMons.
- [eidos](https://github.com/Project-Holon/eidos) by Oukil Ilias and Project Holon ([v0.3.0](https://github.com/Project-Holon/eidos/tree/v0.3.0), MIT, carrying Mozilla's root certificates under MPL-2.0), from the [aletheia](https://github.com/Project-Holon/aletheia) decompilation. Not affiliated with nativeMons.
- [Zakuro](https://github.com/fearkov/zakuro) and [3dsrecomp](https://github.com/fearkov/3dsrecomp) by fearkov (both MIT), for 3DSrecomp+Zakuro, built from [our fork](https://github.com/Hailey-Ross/zakuro) with our own tool that builds each game's code on your PC. [Zig](https://ziglang.org) (MIT), the C compiler it uses, is fetched from ziglang.org for the first build. Not affiliated with nativeMons.
- Optional 3DS emulators, downloaded only when you choose one, each built from our fork with small changes for nativeMons (each build's source is on its release): [Azahar](https://github.com/azahar-emu/azahar) by the Azahar team, from Citra (GPL-2.0-or-later; [our fork](https://github.com/Hailey-Ross/azahar)), and [AzaharPlus](https://github.com/AzaharPlus/AzaharPlus) by its contributors, from Azahar (GPL-3.0; [our fork](https://github.com/Hailey-Ross/AzaharPlus), without its system-file downloader). They show as "Azahar-modified (nativeMons)" and so on: they aren't the official builds, and their authors aren't affiliated with nativeMons.
- [Pokémon Infinite Fusion](https://github.com/infinitefusion/infinitefusion-e18) by chardub (Frogman) and its contributors, made with Pokémon Essentials; its custom fusion sprites are by the Infinite Fusion artist community. Not included: the launcher imports it from your own copy or its GitHub, or runs your own installation. Not affiliated with nativeMons.
- [PKHeX.Core](https://github.com/kwsch/PKHeX) by Kaphotics and contributors.
- [OpenHome](https://github.com/andrewbenington/OpenHome) by Andrew Benington (GPL-3.0), running on [Node.js](https://nodejs.org).
- [mGBA](https://github.com/mgba-emu/mgba) by endrift and contributors (MPL-2.0), in the GBA player with our widescreen change, and as its [libretro](https://www.libretro.com) core for romhacks' title screens.
- Pokemon GBA Widescreen by mamesj (in Pokémon Fulldex), whose idea and game protocol the GBA player follows; its widescreen patches are our own, written from the [pret](https://github.com/pret) decompilations' names.
- Widescreen for romhacks and other versions in the GBA player: PokeDaisy's EXPAND (GPL-3.0), unchanged. Based on PokeDaisy by Lidor Itzhari - https://github.com/lidor30/pokedaisy
- [rcheevos](https://github.com/RetroAchievements/rcheevos) by the RetroAchievements team (MIT), for RetroAchievements in the GBA player, through Pokémon Fulldex's achievements code.
- [LÖVE](https://github.com/love2d/love), which runs Gen1Recomp.
- The [Gen1Recomp community mod index](https://github.com/bryanthaboi/gen1recomp-mod-index), read for **Find mods**. Its listings are by the mods' authors, and the mods are theirs.
- [hails.nds-Patcher](https://github.com/Hailey-Ross/hails.nds-Patcher) by Hails.
- Pokédex entries, type charts, evolutions and where to find each Pokémon from [PokéAPI](https://pokeapi.co) (BSD 3-Clause).
- The game-aware Pokédex was inspired by [pokedex-cli](https://github.com/nahtanpng/pokedex-cli) by nahtanpng.
- Pokémon pictures served by [hailsDotGO](https://github.com/Hailey-Ross/hailsDotGO) at pogo.hails.app, from the [PokeAPI sprites](https://github.com/PokeAPI/sprites) collection. The busy Poké Ball is based on its "Updating" page.
- [Noto Sans](https://notofonts.github.io) by Google (SIL Open Font License 1.1), included for where Windows' own fonts aren't installed, such as Linux.
- Launcher design from the Skate 3 Rust Engine's [hails-additions](https://github.com/Hailey-Ross/rusty-trucks/tree/hails-additions) branch.
- Rust launcher: its open-source libraries are listed with their licenses in `licenses\rust-crates.txt`. Noto Sans Symbols 2: Copyright 2022 The Noto Project Authors (github.com/notofonts/symbols), SIL Open Font License 1.1, see `fonts/NotoSansSymbols2-OFL.txt`.
- [DejaVu Sans](https://dejavu-fonts.github.io) (Bitstream Vera license; DejaVu's changes are in the public domain), for symbols such as ♀ and ♂; see `fonts/DejaVuSans-LICENSE.txt`.

Not affiliated with or endorsed by Nintendo, Creatures Inc., GAME FREAK inc. or The Pokémon Company. Pokémon and all
related names belong to their owners.

## License

GPL-3.0-or-later (see `LICENSE`). Each engine keeps its own license and credits, including the additional terms in
Gen1Recomp's `LICENSE.MD`.
